//! Tłumaczenie napisów na żywo lokalnym modelem AI (ten sam wybór co asystent: Ollama albo GGUF przez llama-server).
//! Osobny wątek: odbiera kawałki z wątku napisów, zaległe tłumaczy razem i wysyła zdarzenie `live-translation`.
use crate::commands::summarize::{choose_backend, ollama_tags, spawn_sidecar, BackendChoice, OLLAMA_BASE_URL};
use anyhow::{anyhow, Result};
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

/// Kawałek tekstu z Whispera do przetłumaczenia.
#[derive(Clone, Debug)]
pub struct Piece {
    pub id: u64,
    pub text: String,
    /// Kod języka z Whispera („en”, „pl”…).
    pub lang: String,
}

/// Zdarzenie `live-translation`: tłumaczenie kawałków `ids` (tekst należy do ostatniego).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Translation {
    pub ids: Vec<u64>,
    pub text: String,
    pub process_ms: u64,
}

/// Dokąd wysyłać zapytania.
#[derive(Debug)]
pub enum Endpoint {
    Ollama { model: String },
    OpenAi { base_url: String, model: String },
}

/// Angielska nazwa języka do promptu; `None` dla nieobsługiwanego celu.
pub fn lang_name(code: &str) -> Option<&'static str> {
    match code {
        "pl" => Some("Polish"),
        "en" => Some("English"),
        "de" => Some("German"),
        _ => None,
    }
}

pub fn system_prompt(target: &str) -> String {
    format!(
        "You translate live speech captions into {target}. Translate the text in <current> into {target}. \
         <previous> is only context, do not translate or repeat it. Output only the translation of <current>, \
         without quotes, notes or explanations."
    )
}

pub fn user_prompt(previous: &str, current: &str) -> String {
    if previous.is_empty() {
        format!("<current>{current}</current>")
    } else {
        format!("<previous>{previous}</previous>\n<current>{current}</current>")
    }
}

/// Zabiera z kolejki wszystko, co czeka. Zwraca kawałki do tłumaczenia (ich id i złączony tekst);
/// kawałki już w języku docelowym są pomijane (interfejs pokazuje je bez zmian).
pub fn take_batch(queue: &mut Vec<Piece>, target: &str) -> Option<(Vec<u64>, String)> {
    let pieces: Vec<Piece> = queue.drain(..).filter(|p| p.lang != target && !p.text.trim().is_empty()).collect();
    if pieces.is_empty() {
        return None;
    }
    let ids = pieces.iter().map(|p| p.id).collect();
    let text = pieces.iter().map(|p| p.text.trim()).collect::<Vec<_>>().join(" ");
    Some((ids, text))
}

/// Adres i treść zapytania bez strumieniowania.
pub fn request(endpoint: &Endpoint, system: &str, user: &str) -> (String, Value) {
    let messages = json!([
        { "role": "system", "content": system },
        { "role": "user", "content": user }
    ]);
    match endpoint {
        Endpoint::Ollama { model } => (
            format!("{OLLAMA_BASE_URL}/api/chat"),
            json!({ "model": model, "stream": false, "think": false, "messages": messages,
                    "options": { "temperature": 0.2, "num_ctx": 4096 } }),
        ),
        Endpoint::OpenAi { base_url, model } => (
            format!("{base_url}/v1/chat/completions"),
            json!({ "model": model, "stream": false, "temperature": 0.2, "messages": messages }),
        ),
    }
}

/// Tekst odpowiedzi z JSON-a Ollamy (`message.content`) albo OpenAI (`choices[0].message.content`).
pub fn parse_response(body: &str) -> Result<String> {
    let v: Value = serde_json::from_str(body).map_err(|e| anyhow!("Nieczytelna odpowiedź modelu AI: {e}"))?;
    let content = v
        .pointer("/message/content")
        .or_else(|| v.pointer("/choices/0/message/content"))
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow!("Odpowiedź modelu AI bez tekstu"))?;
    Ok(clean_output(content))
}

/// Usuwa typowe dodatki małych modeli: znaczniki, cudzysłowy wokół całości, blok myślenia.
pub fn clean_output(raw: &str) -> String {
    let mut s = raw.trim();
    if let Some(end) = s.find("</think>") {
        s = s[end + "</think>".len()..].trim();
    }
    let s = s.trim_start_matches("<current>").trim_end_matches("</current>").trim();
    let quoted = s.len() >= 2
        && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('„') && s.ends_with('”')));
    let s = if quoted {
        let first = s.chars().next().map_or(0, char::len_utf8);
        let last = s.chars().last().map_or(0, char::len_utf8);
        &s[first..s.len() - last]
    } else {
        s
    };
    s.trim().to_string()
}

/// Ostatnie znaki tekstu (kontekst dla następnego zapytania).
fn tail(text: &str, max: usize) -> String {
    let count = text.chars().count();
    text.chars().skip(count.saturating_sub(max)).collect()
}

/// Wątek tłumacza: działa do ustawienia `stop` albo zamknięcia kanału. Błędy idą jako `live-translation-error`.
pub fn run(app: AppHandle, preferred_llm: Option<String>, target: String, rx: Receiver<Piece>, stop: Arc<AtomicBool>) {
    tauri::async_runtime::block_on(async move {
        if let Err(e) = run_inner(&app, preferred_llm.as_deref(), &target, &rx, &stop).await {
            super::log_line(&format!("tłumacz: błąd: {e}"));
            let _ = app.emit("live-translation-error", e.to_string());
        }
    });
}

async fn run_inner(
    app: &AppHandle,
    preferred_llm: Option<&str>,
    target: &str,
    rx: &Receiver<Piece>,
    stop: &Arc<AtomicBool>,
) -> Result<()> {
    let target_name = lang_name(target).ok_or_else(|| anyhow!("Nieobsługiwany język tłumaczenia: {target}"))?;
    let tags = ollama_tags().await;
    let mut child = None;
    let endpoint = match choose_backend(app, preferred_llm, tags.as_deref()) {
        Some(BackendChoice::Ollama(model)) => Endpoint::Ollama { model },
        Some(BackendChoice::Gguf(path, spec)) => {
            let (c, base_url, model) = spawn_sidecar(app, stop, &path, spec).await?;
            child = Some(c);
            Endpoint::OpenAi { base_url, model }
        }
        None => return Err(anyhow!("Brak modelu AI do tłumaczenia. Pobierz model w panelu asystenta albo uruchom Ollamę.")),
    };
    super::log_line(&format!("tłumacz: {endpoint:?}, cel {target}"));
    let result = translate_loop(&endpoint, target, target_name, rx, stop, |t| {
        let _ = app.emit("live-translation", t);
    })
    .await;
    if let Some(c) = child {
        let _ = c.kill();
    }
    result
}

async fn translate_loop(
    endpoint: &Endpoint,
    target: &str,
    target_name: &str,
    rx: &Receiver<Piece>,
    stop: &AtomicBool,
    mut emit: impl FnMut(Translation),
) -> Result<()> {
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(120))
        .build()?;
    let system = system_prompt(target_name);
    let mut queue: Vec<Piece> = Vec::new();
    let mut previous = String::new();
    loop {
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        while let Ok(p) = rx.try_recv() {
            queue.push(p);
        }
        let Some((ids, text)) = take_batch(&mut queue, target) else {
            tokio::time::sleep(Duration::from_millis(200)).await;
            continue;
        };
        let started = Instant::now();
        let (url, payload) = request(endpoint, &system, &user_prompt(&previous, &text));
        let send = async {
            let resp = client.post(&url).json(&payload).send().await?;
            let status = resp.status();
            let body = resp.text().await?;
            Ok::<_, reqwest::Error>((status, body))
        };
        // Stop przerywa czekanie na model (porzucone połączenie kończy generowanie).
        let (status, body) = tokio::select! {
            r = send => r.map_err(|e| anyhow!("Błąd połączenia z modelem AI: {e}"))?,
            _ = async { while !stop.load(Ordering::Relaxed) { tokio::time::sleep(Duration::from_millis(100)).await } } => return Ok(()),
        };
        if !status.is_success() {
            return Err(anyhow!("Model AI zwrócił błąd {status}: {}", body.chars().take(300).collect::<String>()));
        }
        let translated = parse_response(&body)?;
        let process_ms = started.elapsed().as_millis() as u64;
        super::log_line(&format!("tłumacz: {} kawałków, {process_ms} ms: {:?}", ids.len(), tail(&translated, 120)));
        if !translated.is_empty() {
            previous = tail(&translated, 300);
            emit(Translation { ids, text: translated, process_ms });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(id: u64, text: &str, lang: &str) -> Piece {
        Piece { id, text: text.into(), lang: lang.into() }
    }

    #[test]
    fn batch_joins_pending_and_skips_target_language() {
        let mut q = vec![piece(1, "Hello there.", "en"), piece(2, "Dzień dobry.", "pl"), piece(3, " How are you? ", "en")];
        let (ids, text) = take_batch(&mut q, "pl").unwrap();
        assert_eq!(ids, vec![1, 3]);
        assert_eq!(text, "Hello there. How are you?");
        assert!(q.is_empty());
        assert!(take_batch(&mut q, "pl").is_none());
        let mut only_target = vec![piece(4, "Cześć", "pl")];
        assert!(take_batch(&mut only_target, "pl").is_none());
        assert!(only_target.is_empty());
    }

    #[test]
    fn prompt_marks_context_and_current() {
        assert_eq!(user_prompt("", "Hi"), "<current>Hi</current>");
        assert_eq!(user_prompt("Cześć.", "Hi"), "<previous>Cześć.</previous>\n<current>Hi</current>");
        assert!(system_prompt("Polish").contains("into Polish"));
        assert_eq!(lang_name("de"), Some("German"));
        assert_eq!(lang_name("fr"), None);
    }

    #[test]
    fn parses_ollama_and_openai_responses() {
        let ollama = r#"{"model":"x","message":{"role":"assistant","content":" Dzień dobry. "},"done":true}"#;
        assert_eq!(parse_response(ollama).unwrap(), "Dzień dobry.");
        let openai = r#"{"choices":[{"index":0,"message":{"role":"assistant","content":"Guten Tag."}}]}"#;
        assert_eq!(parse_response(openai).unwrap(), "Guten Tag.");
        assert!(parse_response(r#"{"error":"x"}"#).is_err());
        assert!(parse_response("nie json").is_err());
    }

    #[test]
    fn cleans_model_extras() {
        assert_eq!(clean_output("\"Dzień dobry.\""), "Dzień dobry.");
        assert_eq!(clean_output("„Dzień dobry.”"), "Dzień dobry.");
        assert_eq!(clean_output("<think>hmm</think>\nHallo."), "Hallo.");
        assert_eq!(clean_output("<current>Hallo.</current>"), "Hallo.");
        assert_eq!(clean_output("Ala ma \"kota\""), "Ala ma \"kota\"");
    }

    /// Prawdziwy model: Ollama (LIVE_TEST_OLLAMA=nazwa) albo serwer OpenAI (LIVE_TEST_OPENAI=http://127.0.0.1:port).
    /// Uruchom: LIVE_TEST_OLLAMA=qwen3.5:9b cargo test translate_real_model -- --ignored --nocapture
    #[test]
    #[ignore]
    fn translate_real_model() {
        let endpoint = match (std::env::var("LIVE_TEST_OLLAMA"), std::env::var("LIVE_TEST_OPENAI")) {
            (Ok(model), _) => Endpoint::Ollama { model },
            (_, Ok(base_url)) => Endpoint::OpenAi { base_url, model: "test".into() },
            _ => panic!("ustaw LIVE_TEST_OLLAMA albo LIVE_TEST_OPENAI"),
        };
        let target = std::env::var("LIVE_TEST_TARGET").unwrap_or_else(|_| "pl".into());
        let lines = [
            "Now if that estimate is correct, that would make believing stress is bad for you the 15th largest cause of death in the United States,",
            "killing more people than skin cancer, HIV/AIDS and homicide.",
            "You can see why this study freaked me out.",
        ];
        let (tx, rx) = std::sync::mpsc::channel();
        for (i, l) in lines.iter().enumerate() {
            tx.send(Piece { id: i as u64 + 1, text: l.to_string(), lang: "en".into() }).unwrap();
        }
        let stop = Arc::new(AtomicBool::new(false));
        let mut got = Vec::new();
        let stopper = Arc::clone(&stop);
        tauri::async_runtime::block_on(async {
            translate_loop(&endpoint, &target, lang_name(&target).unwrap(), &rx, &stop, |t| {
                println!("[{:?}, {} ms] {}", t.ids, t.process_ms, t.text);
                got.push(t);
                stopper.store(true, Ordering::Relaxed);
            })
            .await
            .unwrap();
        });
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].ids, vec![1, 2, 3]);
        assert!(!got[0].text.is_empty());
    }

    #[test]
    fn requests_are_non_streaming() {
        let (url, body) = request(&Endpoint::Ollama { model: "qwen".into() }, "s", "u");
        assert!(url.ends_with("/api/chat"));
        assert_eq!(body["stream"], false);
        assert_eq!(body["think"], false);
        let (url, body) = request(&Endpoint::OpenAi { base_url: "http://127.0.0.1:1".into(), model: "m".into() }, "s", "u");
        assert_eq!(url, "http://127.0.0.1:1/v1/chat/completions");
        assert_eq!(body["messages"][1]["content"], "u");
    }
}
