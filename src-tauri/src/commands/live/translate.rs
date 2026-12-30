//! Tłumaczenie napisów na żywo lokalnym modelem AI (ten sam wybór co asystent: Ollama albo GGUF przez llama-server).
//! Osobny wątek: odbiera kawałki z wątku napisów, zaległe tłumaczy razem i wysyła zdarzenie `live-translation`.
use crate::commands::model::AVAILABLE_LLM_MODELS;
use crate::commands::summarize::{
    best_gguf, choose_backend, is_available, no_backend_error, ollama_tags, spawn_sidecar, BackendChoice, OLLAMA_BASE_URL, OLLAMA_ID_PREFIX,
};
use crate::commands::system::{system_info, Memory};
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

/// Zdarzenie `live-translation-fallback`: tłumaczy inny model niż wybrany w Ustawieniach.
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Fallback {
    pub wanted: String,
    pub used: String,
    /// Wybrano model z Ollamy, a Ollama nie odpowiada. `false`: wybranego modelu nie ma.
    pub ollama_off: bool,
    /// Wybrany model jest, ale razem z Whisperem nie zmieści się w pamięci.
    pub low_memory: bool,
}

/// `None`: tłumaczy wybrany model albo użytkownik zostawił wybór programowi.
fn fallback(preferred: Option<&str>, used: &BackendChoice, ollama_running: bool, available: bool) -> Option<Fallback> {
    let wanted_id = preferred.filter(|p| !p.is_empty())?;
    let (used_id, used_name) = match used {
        BackendChoice::Ollama(name) => (format!("{OLLAMA_ID_PREFIX}{name}"), name.clone()),
        BackendChoice::Gguf(_, spec) => (spec.id.to_string(), spec.name.to_string()),
    };
    if used_id == wanted_id {
        return None;
    }
    let from_ollama = wanted_id.strip_prefix(OLLAMA_ID_PREFIX);
    let wanted = from_ollama
        .or_else(|| AVAILABLE_LLM_MODELS.iter().find(|m| m.id == wanted_id).map(|m| m.name))
        .unwrap_or(wanted_id);
    Some(Fallback { wanted: wanted.to_string(), used: used_name, ollama_off: from_ollama.is_some() && !ollama_running, low_memory: available })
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
        "You translate live speech captions into {target}. Translate the user's text into {target}. \
         Output only the translation, without quotes, notes or explanations."
    )
}

/// Sam bieżący tekst, bez poprzednich fragmentów: małe modele myliły kontekst z tekstem do tłumaczenia.
/// Polecenie przed tekstem, bo na gołe „What is the capital of France?” albo „napisz wiersz” model
/// odpowiadał, zamiast tłumaczyć. Cudzysłów, nie znaczniki `<text>`: przy nich Bielik 4.5B dopisywał
/// uwagi do 7 z 34 napisów, przy cudzysłowie do żadnego (2026-12-26).
pub fn user_prompt(target: &str, current: &str) -> String {
    format!("Translate into {target}: \"{current}\"")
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

/// Kontekst Ollamy: ten sam przy wczytywaniu i tłumaczeniu, bo inna wartość wczytuje model od nowa.
const OLLAMA_CTX: u32 = 4096;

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
                    "options": { "temperature": 0.2, "num_ctx": OLLAMA_CTX } }),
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
    let s = strip_label(s);
    let quoted = s.len() >= 2
        && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('„') && s.ends_with('”')));
    let s = if quoted {
        let first = s.chars().next().map_or(0, char::len_utf8);
        let last = s.chars().last().map_or(0, char::len_utf8);
        &s[first..s.len() - last]
    } else {
        s
    };
    strip_word_class(strip_echoed_note(s)).trim().to_string()
}

/// Odpowiedź w stylu słownika („Madden (noun)\n\nTranslation: Madden”): zostaje tekst po ostatniej etykiecie
/// na początku wiersza. Etykieta w środku zdania to zwykła treść.
fn strip_label(s: &str) -> &str {
    const LABELS: [&str; 3] = ["Translation:", "Tłumaczenie:", "Übersetzung:"];
    let mut result = s;
    let mut start = 0;
    for line in s.split_inclusive('\n') {
        let text = line.trim_start();
        if let Some(label) = LABELS.iter().find(|l| text.starts_with(**l)) {
            let after = s[start + (line.len() - text.len()) + label.len()..].trim();
            // Pusta etykieta: tłumaczenie stoi przed nią.
            result = if after.is_empty() { s[..start].trim() } else { after };
        }
        start += line.len();
    }
    result
}

/// Usuwa z końca nazwę części mowy albo rodzaju słowa, np. „(noun)”. Inne nawiasy zostają.
fn strip_word_class(s: &str) -> &str {
    const CLASSES: [&str; 18] = [
        "noun", "proper noun", "verb", "adjective", "adverb", "name", "surname", "rzeczownik", "czasownik", "przymiotnik",
        "przysłówek", "imię", "nazwisko", "nazwa własna", "substantiv", "adjektiv", "eigenname", "nachname",
    ];
    let t = s.trim_end();
    let Some((before, class)) = t.strip_suffix(')').and_then(|t| t.rsplit_once('(')) else { return s };
    if CLASSES.contains(&class.trim().to_lowercase().as_str()) {
        before.trim_end()
    } else {
        s
    }
}

/// Usuwa dopisek w nawiasie na końcu, który powtarza polecenie, np. „(no quotes, no explanations)”.
/// Nawias w środku zdania i nawiasy bez słów z polecenia (np. „(applause)”) zostają.
fn strip_echoed_note(s: &str) -> &str {
    let t = s.trim_end();
    let open = match t.chars().last() {
        Some(')') => t.rfind('('),
        Some(']') => t.rfind('['),
        _ => None,
    };
    let Some(open) = open else { return s };
    let note = t[open..].to_lowercase();
    if ["quote", "note", "explanation", "translat"].iter().any(|w| note.contains(w)) {
        t[..open].trim_end()
    } else {
        s
    }
}

/// Cyrylica albo znaki chińskie, japońskie i koreańskie (także ich interpunkcja). W tłumaczeniu na pl, en i de to błąd:
/// małe modele Qwen wtrącają je w środek zdania.
fn has_foreign_script(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(c, '\u{0400}'..='\u{052F}' | '\u{3000}'..='\u{30FF}' | '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}'
            | '\u{AC00}'..='\u{D7AF}' | '\u{F900}'..='\u{FAFF}' | '\u{FF00}'..='\u{FFEF}' | '\u{20000}'..='\u{3FFFF}')
    })
}

/// Słowa sklejone znakiem zamiast spacji: Qwen po ponowieniu dał „jest+zly+ze+twoje+…” (2026-12-26).
fn has_joined_words(source: &str, text: &str) -> bool {
    ['+', '_'].into_iter().any(|sep| {
        let joints = |s: &str| {
            s.split(sep).collect::<Vec<_>>().windows(2)
                .filter(|w| w[0].ends_with(char::is_alphabetic) && w[1].starts_with(char::is_alphabetic)).count()
        };
        joints(text) >= 2 && joints(text) > joints(source)
    })
}

/// Odpowiedź, której nie wolno pokazać jako tłumaczenia.
fn is_broken(source: &str, text: &str) -> bool {
    has_foreign_script(text) || has_joined_words(source, text)
}

/// Wczytywanie modelu z wolnego dysku trwa nawet minuty (pendrive, 2026-12-19).
const LOAD_TIMEOUT: Duration = Duration::from_secs(300);

/// Wątek tłumacza: działa do ustawienia `stop` albo zamknięcia kanału. Błędy idą jako `live-translation-error`,
/// a nazwa wczytywanego modelu jako `live-translation-loading` (pusta: koniec wczytywania).
pub fn run(app: AppHandle, preferred_llm: Option<String>, device: Option<String>, whisper_gb: f32, target: String, rx: Receiver<Piece>, stop: Arc<AtomicBool>) {
    tauri::async_runtime::block_on(async move {
        let result = run_inner(&app, preferred_llm.as_deref(), device.as_deref(), whisper_gb, &target, &rx, &stop).await;
        let _ = app.emit("live-translation-loading", "");
        if let Err(e) = result {
            // Stop w trakcie wczytywania przerywa start modelu: to nie jest błąd.
            if stop.load(Ordering::Relaxed) {
                super::log_line(&format!("tłumacz: przerwany przez Stop: {e}"));
                return;
            }
            super::log_line(&format!("tłumacz: błąd: {e}"));
            let _ = app.emit("live-translation-error", e.to_string());
        }
    });
}

async fn run_inner(
    app: &AppHandle,
    preferred_llm: Option<&str>,
    device: Option<&str>,
    whisper_gb: f32,
    target: &str,
    rx: &Receiver<Piece>,
    stop: &Arc<AtomicBool>,
) -> Result<()> {
    let target_name = lang_name(target).ok_or_else(|| anyhow!("Nieobsługiwany język tłumaczenia: {target}"))?;
    let tags = ollama_tags().await;
    let mut child = None;
    let choice = choose_backend(app, preferred_llm, tags.as_deref(), best_gguf(target), &Memory { info: system_info(), extra_gb: whisper_gb });
    let available = preferred_llm.is_some_and(|id| is_available(app, id, tags.as_deref()));
    // Przed startem modelu, bo jego wczytywanie trwa.
    if let Some(f) = choice.as_ref().and_then(|c| fallback(preferred_llm, c, tags.is_some(), available)) {
        super::log_line(&format!("tłumacz: zapasowy model „{}” zamiast „{}” (Ollama nie odpowiada: {}, za mało pamięci: {})", f.used, f.wanted, f.ollama_off, f.low_memory));
        let _ = app.emit("live-translation-fallback", f);
    }
    let started = Instant::now();
    let loading = |name: &str| {
        super::log_line(&format!("tłumacz: wczytywanie modelu „{name}”"));
        let _ = app.emit("live-translation-loading", name);
    };
    let endpoint = match choice {
        Some(BackendChoice::Ollama(model)) => {
            loading(&model);
            if !load_ollama(OLLAMA_BASE_URL, &model, stop).await? {
                super::log_line("tłumacz: Stop przerwał wczytywanie modelu, nic nie przetłumaczono");
                return Ok(());
            }
            Endpoint::Ollama { model }
        }
        Some(BackendChoice::Gguf(path, spec)) => {
            loading(spec.name);
            let (c, base_url, model) = spawn_sidecar(app, stop, &path, spec, device).await?;
            child = Some(c);
            Endpoint::OpenAi { base_url, model }
        }
        None => return Err(no_backend_error(app)),
    };
    super::log_line(&format!("tłumacz: {endpoint:?}, cel {target}, model gotowy po {} ms", started.elapsed().as_millis()));
    let _ = app.emit("live-translation-loading", "");
    let result = translate_loop(&endpoint, target, target_name, rx, stop, |t| {
        let _ = app.emit("live-translation", t);
    })
    .await;
    if let Some(c) = child {
        let _ = c.kill();
    }
    result
}

/// Każe Ollamie wczytać model (puste `messages`), z tym samym kontekstem co tłumaczenie, żeby nie wczytywała go ponownie.
/// `false`: Stop przerwał czekanie.
async fn load_ollama(base_url: &str, model: &str, stop: &AtomicBool) -> Result<bool> {
    let client = reqwest::Client::builder().connect_timeout(Duration::from_secs(10)).timeout(LOAD_TIMEOUT).build()?;
    let payload = json!({ "model": model, "stream": false, "messages": [], "options": { "num_ctx": OLLAMA_CTX } });
    let resp = tokio::select! {
        r = client.post(format!("{base_url}/api/chat")).json(&payload).send() => r.map_err(|e| anyhow!("Nie można wczytać modelu „{model}” w Ollamie: {e}"))?,
        _ = wait_for_stop(stop) => return Ok(false),
    };
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(anyhow!("Nie można wczytać modelu „{model}” w Ollamie ({status}): {}", body.chars().take(300).collect::<String>()));
    }
    Ok(true)
}

async fn wait_for_stop(stop: &AtomicBool) {
    while !stop.load(Ordering::Relaxed) {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Wpis w logu po Stop: ile kawałków zostało bez tłumaczenia.
fn log_unfinished(in_flight: usize, queue: &mut Vec<Piece>, rx: &Receiver<Piece>, target: &str) {
    queue.extend(rx.try_iter());
    let left = in_flight + take_batch(queue, target).map_or(0, |(ids, _)| ids.len());
    if left > 0 {
        super::log_line(&format!("tłumacz: Stop, kawałków bez tłumaczenia: {left}"));
    }
}

/// Jedno zapytanie do modelu. `None`: Stop przerwał czekanie (porzucone połączenie kończy generowanie).
async fn ask(client: &reqwest::Client, endpoint: &Endpoint, system: &str, target_name: &str, text: &str, stop: &AtomicBool) -> Result<Option<String>> {
    let (url, payload) = request(endpoint, system, &user_prompt(target_name, text));
    let send = async {
        let resp = client.post(&url).json(&payload).send().await?;
        let status = resp.status();
        let body = resp.text().await?;
        Ok::<_, reqwest::Error>((status, body))
    };
    let (status, body) = tokio::select! {
        r = send => r.map_err(|e| anyhow!("Błąd połączenia z modelem AI: {e}"))?,
        _ = wait_for_stop(stop) => return Ok(None),
    };
    if !status.is_success() {
        return Err(anyhow!("Model AI zwrócił błąd {status}: {}", body.chars().take(300).collect::<String>()));
    }
    parse_response(&body).map(Some)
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
    let strict = format!("{system} Write only in {target_name}, using only the Latin alphabet.");
    let mut queue: Vec<Piece> = Vec::new();
    loop {
        if stop.load(Ordering::Relaxed) {
            log_unfinished(0, &mut queue, rx, target);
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
        let Some(mut translated) = ask(&client, endpoint, &system, target_name, &text, stop).await? else {
            log_unfinished(ids.len(), &mut queue, rx, target);
            return Ok(());
        };
        if is_broken(&text, &translated) {
            super::log_line(&format!("tłumacz: zepsuta odpowiedź, ponawiam: {}", super::for_log(&translated)));
            match ask(&client, endpoint, &strict, target_name, &text, stop).await? {
                None => {
                    log_unfinished(ids.len(), &mut queue, rx, target);
                    return Ok(());
                }
                // Drugi raz źle: zostaje oryginał na ekranie.
                Some(second) if is_broken(&text, &second) => {
                    super::log_line(&format!("tłumacz: znowu zepsuta odpowiedź, zostaje oryginał: {}", super::for_log(&second)));
                    continue;
                }
                Some(second) => translated = second,
            }
        }
        let process_ms = started.elapsed().as_millis() as u64;
        super::log_line(&format!("tłumacz: {} kawałków, {process_ms} ms: {}", ids.len(), super::for_log(&translated)));
        if !translated.is_empty() {
            emit(Translation { ids, text: translated, process_ms });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::summarize::choose_backend_in;
    use crate::commands::system::SystemInfo;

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
    fn prompt_has_only_the_current_text() {
        // Mały model (Qwen 3B, test na Macu 2026-12-18) z poprzednim fragmentem w prompcie
        // potrafił przetłumaczyć ponownie poprzedni fragment zamiast bieżącego.
        assert_eq!(user_prompt("Polish", "Hi there."), "Translate into Polish: \"Hi there.\"");
        assert!(!system_prompt("Polish").contains("previous"));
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
    fn reports_a_fallback_model_with_the_reason() {
        let qwen = &AVAILABLE_LLM_MODELS[0];
        let gguf = BackendChoice::Gguf("x.gguf".into(), qwen);
        let off = fallback(Some("ollama:gemma4:e4b"), &gguf, false, false).unwrap();
        assert_eq!(off, Fallback { wanted: "gemma4:e4b".into(), used: qwen.name.into(), ollama_off: true, low_memory: false });
        // Ollama działa, ale modelu już w niej nie ma.
        let removed = fallback(Some("ollama:gemma4:e4b"), &BackendChoice::Ollama("qwen3.5:9b".into()), true, false).unwrap();
        assert_eq!((removed.used.as_str(), removed.ollama_off), ("qwen3.5:9b", false));
        // Usunięty plik GGUF: nazwa modelu zamiast id, niezależnie od Ollamy.
        let file = fallback(Some("bielik-4.5b"), &gguf, false, false).unwrap();
        assert!(file.wanted.starts_with("Bielik 4.5B") && !file.ollama_off && !file.low_memory);
        // Plik jest, a działa inny model: wybrany był za duży.
        assert!(fallback(Some("bielik-4.5b"), &gguf, false, true).unwrap().low_memory);
        // Wybrany model albo wybór automatyczny: bez informacji.
        assert_eq!(fallback(Some(qwen.id), &gguf, false, true), None);
        assert_eq!(fallback(Some("ollama:a"), &BackendChoice::Ollama("a".into()), true, true), None);
        assert_eq!(fallback(None, &gguf, false, false), None);
        assert_eq!(fallback(Some(""), &gguf, false, false), None);
    }

    fn mac(ram_gb: f32) -> Memory {
        Memory { info: SystemInfo { ram_gb, gpu_vram_gb: None, unified_memory: true }, extra_gb: 2400.0 / 1024.0 }
    }

    fn roomy() -> Memory {
        mac(64.0)
    }

    /// Bez Ollamy i bez pobranych modeli nie ma czym tłumaczyć: `run_inner` zgłasza wtedy „Tłumaczenie niedostępne”.
    #[test]
    fn no_backend_without_ollama_and_models() {
        let empty = std::env::temp_dir().join(format!("silowhisper-no-models-{}", std::process::id()));
        std::fs::create_dir_all(&empty).unwrap();
        for preferred in [None, Some("ollama:gemma4:e4b"), Some("bielik-4.5b")] {
            assert!(choose_backend_in(Some(&empty), preferred, None, None, &roomy()).is_none());
            assert!(choose_backend_in(Some(&empty), preferred, Some(&[]), None, &roomy()).is_none());
            assert!(choose_backend_in(None, preferred, None, None, &roomy()).is_none());
        }
        std::fs::remove_dir(&empty).unwrap();
    }

    /// Pliki rzadkie: właściwy rozmiar bez zajmowania dysku (na Windows `set_len` rezerwuje miejsce).
    #[cfg(unix)]
    #[test]
    fn polish_fallback_prefers_bielik() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("silowhisper-gguf-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let install = |id: &str| {
            let spec = AVAILABLE_LLM_MODELS.iter().find(|m| m.id == id).unwrap();
            let mut f = std::fs::File::create(dir.join(spec.filename)).unwrap();
            f.write_all(b"GGUF").unwrap();
            f.set_len(spec.size_bytes).unwrap();
        };
        let choose = |preferred: &str, target: &str, memory: Memory| match choose_backend_in(Some(&dir), Some(preferred), None, best_gguf(target), &memory) {
            Some(BackendChoice::Gguf(_, spec)) => spec.id,
            _ => "brak",
        };
        let picked = |target: &str| choose("ollama:gemma4:e4b", target, roomy());
        install("qwen2.5-3b");
        assert_eq!(picked("pl"), "qwen2.5-3b");
        install("bielik-4.5b");
        assert_eq!((picked("pl"), picked("de"), picked("en")), ("bielik-4.5b", "qwen2.5-3b", "qwen2.5-3b"));
        // Mac z 8 GB: ani automat, ani wybór ręczny nie wczyta Bielika obok Whispera Medium.
        assert_eq!((choose("", "pl", mac(8.0)), choose("bielik-4.5b", "pl", mac(8.0))), ("qwen2.5-3b", "qwen2.5-3b"));
        assert_eq!(choose("bielik-4.5b", "de", mac(16.0)), "bielik-4.5b");
        // Sam Bielik na takim Macu: lepiej błąd niż zatrzymany komputer. Na PC nadal działa.
        std::fs::remove_file(dir.join(AVAILABLE_LLM_MODELS[0].filename)).unwrap();
        assert_eq!(choose("bielik-4.5b", "pl", mac(8.0)), "brak");
        let pc = Memory { info: SystemInfo { ram_gb: 7.7, gpu_vram_gb: None, unified_memory: false }, extra_gb: 2.3 };
        assert_eq!(choose("", "pl", pc), "bielik-4.5b");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn detects_foreign_script_but_not_polish_or_german() {
        // Prawdziwe odpowiedzi Qwen 2.5 3B (Windows, 2026-12-19).
        for bad in ["Jak rozwiązać sznury, które je牢你？", "Nie wierź w一切都你思考的每一件事。", "z力a hard", "カナ", "한국", "Привет", "To jest очень dobre."] {
            assert!(has_foreign_script(bad), "{bad}");
        }
        for good in ["Zażółć gęślą jaźń… „tak” — nie?", "Größe, Übung, Straße", "50 °C × 2 → 100 €", "kąt α = 30°", ""] {
            assert!(!has_foreign_script(good), "{good}");
        }
    }

    #[test]
    fn detects_words_joined_with_plus() {
        assert!(has_joined_words("It is bad that your", "jest+zly+ze+twoje"));
        assert!(has_joined_words("It is bad that your", "To jest+zly+ze twoje"));
        for (src, good) in [("I use C++ and Notepad++.", "Używam C++ i Notepad++."), ("a+b+c is the sum", "a+b+c to suma"), ("Press Ctrl+C now", "Naciśnij Ctrl+C"), ("2+2+2", "2+2+2"), ("Yes.", "Tak.")] {
            assert!(!has_joined_words(src, good), "{good}");
        }
    }

    #[test]
    fn joined_words_after_a_retry_keep_the_original() {
        let (got, requests) = translate_with_fake(vec!["牢你", "jest+zly+ze+twoje"], &["It is bad that your."]);
        assert_eq!((got.len(), requests), (0, 2));
    }

    /// Serwer HTTP z przygotowanymi odpowiedziami; zwraca adres i licznik zapytań.
    fn fake_llm(answers: Vec<&'static str>) -> (Endpoint, Arc<std::sync::atomic::AtomicUsize>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let served = Arc::clone(&count);
        std::thread::spawn(move || {
            for answer in answers {
                let (mut conn, _) = listener.accept().unwrap();
                // Nagłówki i treść według Content-Length.
                let mut got = Vec::new();
                let mut buf = [0u8; 4096];
                loop {
                    let n = conn.read(&mut buf).unwrap();
                    got.extend_from_slice(&buf[..n]);
                    let text = String::from_utf8_lossy(&got).to_lowercase();
                    if let Some(end) = text.find("\r\n\r\n") {
                        let len: usize = text.split("content-length: ").nth(1).and_then(|r| r.lines().next()).unwrap().trim().parse().unwrap();
                        if got.len() >= end + 4 + len || n == 0 {
                            break;
                        }
                    }
                }
                served.fetch_add(1, Ordering::SeqCst);
                let body = json!({ "choices": [{ "message": { "content": answer } }] }).to_string();
                write!(conn, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            }
        });
        (Endpoint::OpenAi { base_url, model: "test".into() }, count)
    }

    /// Wysyła zdania po kolei i zbiera tłumaczenia, aż serwer odpowie `requests` razy.
    fn translate_with_fake(answers: Vec<&'static str>, lines: &[&str]) -> (Vec<Translation>, usize) {
        let requests = answers.len();
        let (endpoint, count) = fake_llm(answers);
        let (tx, rx) = std::sync::mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let mut got = Vec::new();
        let (lines, feeder_stop, seen) = (lines.iter().map(|l| l.to_string()).collect::<Vec<_>>(), Arc::clone(&stop), Arc::clone(&count));
        let feeder = std::thread::spawn(move || {
            for (i, text) in lines.into_iter().enumerate() {
                tx.send(Piece { id: i as u64 + 1, text, lang: "en".into() }).unwrap();
                std::thread::sleep(Duration::from_millis(700));
            }
            let deadline = Instant::now() + Duration::from_secs(5);
            while seen.load(Ordering::SeqCst) < requests && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(20));
            }
            std::thread::sleep(Duration::from_millis(300));
            feeder_stop.store(true, Ordering::Relaxed);
        });
        tauri::async_runtime::block_on(translate_loop(&endpoint, "pl", "Polish", &rx, &stop, |t| got.push(t))).unwrap();
        feeder.join().unwrap();
        (got, count.load(Ordering::SeqCst))
    }

    #[test]
    fn retries_once_when_the_answer_has_cjk() {
        let (got, requests) = translate_with_fake(vec!["które je牢你？", "które cię wiążą?"], &["that tie you down?"]);
        assert_eq!(requests, 2);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].text, "które cię wiążą?");
    }

    #[test]
    fn keeps_the_original_after_two_bad_answers_and_goes_on() {
        let (got, requests) = translate_with_fake(vec!["牢你", "一切", "Dzień dobry."], &["Bad one.", "Good morning."]);
        assert_eq!(requests, 3);
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].ids.as_slice(), got[0].text.as_str()), ([2u64].as_slice(), "Dzień dobry."));
    }

    #[test]
    fn stop_interrupts_loading_the_model() {
        // Serwer przyjmuje połączenie i nie odpowiada, jak Ollama wczytująca duży model.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let stop = Arc::new(AtomicBool::new(false));
        let timer = Arc::clone(&stop);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            timer.store(true, Ordering::Relaxed);
        });
        let started = Instant::now();
        assert!(!tauri::async_runtime::block_on(load_ollama(&url, "x", &stop)).unwrap());
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    /// Prawdziwa Ollama: wczytanie, a potem zapytanie bez ponownego wczytywania.
    /// Uruchom: LIVE_TEST_OLLAMA=gemma4:e4b-it-qat cargo test ollama_loads_before -- --ignored --nocapture
    #[test]
    #[ignore]
    fn ollama_loads_before_the_first_question() {
        let model = std::env::var("LIVE_TEST_OLLAMA").expect("LIVE_TEST_OLLAMA");
        let stop = AtomicBool::new(false);
        tauri::async_runtime::block_on(async {
            let t = Instant::now();
            assert!(load_ollama(OLLAMA_BASE_URL, &model, &stop).await.unwrap());
            println!("wczytanie: {} ms", t.elapsed().as_millis());
            let t = Instant::now();
            let endpoint = Endpoint::Ollama { model: model.clone() };
            let text = ask(&reqwest::Client::new(), &endpoint, &system_prompt("Polish"), "Polish", "Good morning, captain.", &stop).await.unwrap().unwrap();
            println!("pierwsze tłumaczenie: {} ms: {text}", t.elapsed().as_millis());
            assert!(load_ollama(OLLAMA_BASE_URL, "nie-ma-takiego-modelu", &stop).await.is_err());
        });
    }

    #[test]
    fn cleans_model_extras() {
        assert_eq!(clean_output("\"Dzień dobry.\""), "Dzień dobry.");
        assert_eq!(clean_output("„Dzień dobry.”"), "Dzień dobry.");
        assert_eq!(clean_output("<think>hmm</think>\nHallo."), "Hallo.");
        assert_eq!(clean_output("Ala ma \"kota\""), "Ala ma \"kota\"");
    }

    #[test]
    fn drops_echoed_instructions() {
        // Bielik 4.5B dokleił fragment polecenia (log alfy 0.5.2, 2026-12-21).
        assert_eq!(
            clean_output("One of the biggest changes is that\n\n(no quotes, no explanations)"),
            "One of the biggest changes is that"
        );
        assert_eq!(clean_output("Hallo zusammen. (Note: translated from Polish)"), "Hallo zusammen.");
        assert_eq!(clean_output("Good morning.\n[No explanations]"), "Good morning.");
        // Nawiasy z treści wypowiedzi zostają.
        assert_eq!(clean_output("We met (briefly) yesterday."), "We met (briefly) yesterday.");
        assert_eq!(clean_output("Thank you. (applause)"), "Thank you. (applause)");
        assert_eq!(clean_output("Read the note (in red) and sign."), "Read the note (in red) and sign.");
        assert_eq!(clean_output("Done (see notes). Bye [no notes]"), "Done (see notes). Bye");
        // Sam dopisek bez tłumaczenia: nic nie zostaje.
        assert_eq!(clean_output("(no quotes, no explanations)"), "");
    }

    #[test]
    fn drops_dictionary_style_extras() {
        // Bielik 4.5B na pojedyncze słowo (Windows, 2026-12-26).
        assert_eq!(clean_output("Madden (noun)\n\nTranslation: Madden (nazwisko)"), "Madden");
        assert_eq!(clean_output("Translation: Dzień dobry."), "Dzień dobry.");
        assert_eq!(clean_output("Tłumaczenie: \"Dzień dobry.\""), "Dzień dobry.");
        assert_eq!(clean_output("Übersetzung: Guten Tag."), "Guten Tag.");
        assert_eq!(clean_output("Stay (verb)"), "Stay");
        // Pusta etykieta na końcu nie kasuje tłumaczenia.
        assert_eq!(clean_output("Dzień dobry.\nTranslation:"), "Dzień dobry.");
        // Zwykła treść zostaje: etykieta w środku zdania, inne nawiasy, kilka wierszy.
        assert_eq!(clean_output("The best translation: none."), "The best translation: none.");
        assert_eq!(clean_output("Thank you. (applause)"), "Thank you. (applause)");
        assert_eq!(clean_output("Pierwsze zdanie.\n\nDrugie zdanie."), "Pierwsze zdanie.\n\nDrugie zdanie.");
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
