use anyhow::{anyhow, Result};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_shell::process::{Command, CommandChild, CommandEvent};
use tauri_plugin_shell::ShellExt;
use crate::commands::live::log_event;
use crate::commands::{devices, license};
use crate::commands::usage::{grant, remaining_in, Feature, Grant, Usage, FREE_LIMITS_ENABLED};

use crate::commands::model::{
    is_model_file_valid, models_dir, resolve_installed_llm, ModelSpec, AVAILABLE_LLM_MODELS,
};
use crate::commands::system::{assess_fit, system_info, Fit, Memory};

pub(crate) const OLLAMA_BASE_URL: &str = "http://127.0.0.1:11434";
/// Nazwa sidecara (`externalBin` w tauri.conf.json). Unikalna, bo Tauri instaluje
/// go w /usr/bin — `llama-server` kolidowałby z pakietami llama.cpp z dystrybucji.
pub(crate) const SIDECAR_NAME: &str = "ai-transkrypt-llama-server";

/// Maksymalny czas ładowania modelu przez llama-server.
const SIDECAR_STARTUP_TIMEOUT: Duration = Duration::from_secs(120);

/// Szacunek znaków na token. Pomiar na Bieliku: ~2.4 zn./token dla polskiego
/// tekstu — przyjmujemy 2, żeby num_ctx nigdy nie był za mały.
const CHARS_PER_TOKEN: usize = 2;
/// Maksymalny rozmiar jednej części transkrypcji (w szacowanych tokenach).
const CHUNK_TOKENS: usize = 5_000;
/// Zapas kontekstu na odpowiedź modelu (streszczenie, notatki, lista zadań).
/// Redakcja („cleanup”) zwraca tyle tekstu, ile dostała — patrz `output_reserve`.
const OUTPUT_RESERVE_TOKENS: usize = 2_048;
/// Dodatkowy limit dla modeli z Ollamy, które przed odpowiedzią „myślą” (te tokeny też się liczą).
const THINKING_RESERVE_TOKENS: usize = 4_096;
/// Zapas kontekstu na polecenie dla modelu.
const PROMPT_RESERVE_TOKENS: usize = 512;
/// Zapas kontekstu na pytanie i najdłuższą wcześniejszą rozmowę (`HISTORY_EXCHANGES`).
const CONVERSATION_RESERVE_TOKENS: usize = 2_816;
/// Górny limit num_ctx dla Ollamy (VRAM na KV cache).
const MAX_CTX_TOKENS: usize = 16_384;
/// Kontekst sidecara llama-server — mieści jedną część + odpowiedź.
const SIDECAR_CTX_TOKENS: usize = 12_288;

/// Flaga anulowania bieżącego uruchomienia. Każde uruchomienie dostaje własną
/// flagę — nowe uruchomienie anuluje poprzednie zamiast zerować wspólną flagę
/// (wtedy stare zadanie działało dalej i dopisywało tekst do nowego wyniku).
#[derive(Default)]
pub struct SummarizeState {
    current: Mutex<Arc<AtomicBool>>,
    /// Tekst nagrania, którego rozmowa ma pełny dostęp: dopytania o niego nie zużywają limitu.
    conversation: Mutex<Option<String>>,
}

impl SummarizeState {
    /// Rejestruje nowe uruchomienie i anuluje poprzednie.
    fn begin_run(&self) -> Arc<AtomicBool> {
        let flag = Arc::new(AtomicBool::new(false));
        let mut current = self.current.lock().unwrap_or_else(|e| e.into_inner());
        let previous = std::mem::replace(&mut *current, flag.clone());
        previous.store(true, Ordering::SeqCst);
        flag
    }

    fn cancel_current(&self) {
        let current = self.current.lock().unwrap_or_else(|e| e.into_inner());
        current.store(true, Ordering::SeqCst);
    }

    /// Dopytanie w rozmowie, która już dostała pełny dostęp. Pierwsze pytanie zaczyna nową rozmowę.
    fn continues_conversation(&self, text: &str, history: &[Exchange]) -> bool {
        let open = self.conversation.lock().unwrap_or_else(|e| e.into_inner());
        !history.is_empty() && open.as_deref() == Some(text)
    }

    fn open_conversation(&self, text: String) {
        *self.conversation.lock().unwrap_or_else(|e| e.into_inner()) = Some(text);
    }
}

/// Wcześniejsze pytanie i odpowiedź z rozmowy o nagraniu.
#[derive(Clone, Deserialize)]
pub struct Exchange {
    question: String,
    answer: String,
}

/// Kontekst jednego uruchomienia: zdarzenia niosą `run_id`, więc UI odrzuca
/// fragmenty ze starych (anulowanych) uruchomień.
struct Run {
    app: AppHandle,
    cancel_flag: Arc<AtomicBool>,
    run_id: u64,
}

impl Run {
    fn is_cancelled(&self) -> bool {
        self.cancel_flag.load(Ordering::SeqCst)
    }

    fn emit_chunk(&self, chunk: &str, done: bool, backend: &str) {
        let _ = self.app.emit(
            "ai-summary-chunk",
            SummaryChunkPayload {
                run_id: self.run_id,
                chunk: chunk.to_string(),
                done,
                backend: backend.to_string(),
            },
        );
    }

    fn emit_progress(&self, phase: &str, step: usize, total: usize) {
        let _ = self.app.emit(
            "ai-summary-progress",
            SummaryProgressPayload { run_id: self.run_id, phase: phase.to_string(), step, total },
        );
    }
}

fn cancelled_error() -> anyhow::Error {
    anyhow!("Przetwarzanie AI anulowane przez użytkownika.")
}

/// Kończy się, gdy flaga zostanie ustawiona — do `tokio::select!` przy
/// długich oczekiwaniach (prefill potrafi trwać minutami bez żadnego fragmentu).
async fn until_cancelled(flag: &AtomicBool) {
    while !flag.load(Ordering::SeqCst) {
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
}

#[derive(Clone, Serialize)]
pub struct SummaryChunkPayload {
    pub run_id: u64,
    pub chunk: String,
    pub done: bool,
    pub backend: String,
}

/// Postęp przetwarzania długiej transkrypcji (części + łączenie).
#[derive(Clone, Serialize)]
pub struct SummaryProgressPayload {
    pub run_id: u64,
    /// "chunk" — przetwarzanie części, "combine" — łączenie notatek.
    pub phase: String,
    pub step: usize,
    pub total: usize,
}

#[derive(Clone, Serialize)]
pub struct LlmBackendStatus {
    pub ollama_running: bool,
    pub ollama_model: Option<String>,
    pub sidecar_model_ready: bool,
    /// Nazwa lokalnego modelu GGUF (np. "Qwen 2.5 3B Instruct (Q4_K_M)").
    pub sidecar_model_name: Option<String>,
    /// Backend, który zostanie faktycznie użyty: "ollama", "llama.cpp" lub null.
    pub active_backend: Option<String>,
}

#[derive(Deserialize)]
struct OllamaTagsResponse {
    models: Vec<OllamaTagItem>,
}

#[derive(Deserialize)]
pub(crate) struct OllamaTagItem {
    name: String,
    /// Rozmiar wag w bajtach.
    #[serde(default)]
    size: u64,
}

/// Prefiks identyfikatora modelu z Ollamy w wyborze użytkownika (`ollama:qwen2.5:7b`).
/// Identyfikatory bez prefiksu to modele GGUF z katalogu aplikacji.
pub(crate) const OLLAMA_ID_PREFIX: &str = "ollama:";

/// Modele zainstalowane w Ollamie albo `None`, gdy Ollama nie działa.
pub(crate) async fn ollama_tags() -> Option<Vec<OllamaTagItem>> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(450))
        .build()
        .ok()?;
    let resp = client
        .get(format!("{OLLAMA_BASE_URL}/api/tags"))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let tags: OllamaTagsResponse = resp.json().await.ok()?;
    Some(tags.models)
}

pub(crate) async fn detect_ollama_model() -> Option<String> {
    let names: Vec<String> = ollama_tags().await?.into_iter().map(|m| m.name).collect();
    pick_ollama_model(&names)
}

/// Modele chmurowe Ollamy (transkrypcja nie może opuścić komputera) oraz
/// modele do kodu / embeddingów nie nadają się do streszczeń.
fn is_usable_ollama_model(name: &str) -> bool {
    const EXCLUDED: [&str; 4] = ["cloud", "coder", "embed", "code"];
    let lower = name.to_lowercase();
    !EXCLUDED.iter().any(|x| lower.contains(x))
}

/// Wybiera lokalny model czatowy, gdy użytkownik nie wybrał żadnego.
fn pick_ollama_model(names: &[String]) -> Option<String> {
    const PREFERRED: [&str; 6] = ["bielik", "qwen2.5", "qwen3", "gemma", "llama3", "mistral"];

    let usable: Vec<&String> = names.iter().filter(|n| is_usable_ollama_model(n)).collect();

    PREFERRED
        .iter()
        .find_map(|kw| usable.iter().find(|n| n.to_lowercase().contains(kw)))
        .or_else(|| usable.first())
        .map(|n| n.to_string())
}

#[cfg(test)]
mod tests {
    use super::pick_ollama_model;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn prefers_bielik_and_skips_coder_and_cloud() {
        let list = names(&[
            "qwen2.5-coder:7b",
            "SpeakLeash/bielik-11b-v3.0-instruct:Q4_K_M",
            "qwen2.5:7b",
            "gemma4:cloud",
            "gemma2:latest",
        ]);
        assert_eq!(
            pick_ollama_model(&list).as_deref(),
            Some("SpeakLeash/bielik-11b-v3.0-instruct:Q4_K_M")
        );
    }

    #[test]
    fn ollama_memory_estimate_matches_measurements() {
        let gib = 1024.0 * 1024.0 * 1024.0;
        let bielik = super::ollama_memory_gb((6.7 * gib) as u64);
        let qwen = super::ollama_memory_gb((4.7 * gib) as u64);
        assert!((8.6..=9.6).contains(&bielik), "{bielik}");
        assert!((5.3..=6.6).contains(&qwen), "{qwen}");
    }

    /// Program znika nagle, a silnik AI ma się skończyć. Dopóki program działa, silnik zostaje.
    #[cfg(unix)]
    #[test]
    fn engine_ends_when_the_app_is_killed() {
        use std::time::{Duration, Instant};
        let sleep = || std::process::Command::new("sleep").arg("60").spawn().unwrap();
        let (mut app, mut server) = (sleep(), sleep());
        let mut guard = super::start_guard(app.id(), server.id()).unwrap();
        std::thread::sleep(Duration::from_millis(2500));
        assert!(server.try_wait().unwrap().is_none());
        app.kill().unwrap();
        app.wait().unwrap();
        let deadline = Instant::now() + Duration::from_secs(8);
        while server.try_wait().unwrap().is_none() {
            assert!(Instant::now() < deadline, "silnik nadal działa");
            std::thread::sleep(Duration::from_millis(100));
        }
        guard.wait().unwrap();
    }

    #[test]
    fn never_picks_cloud_or_coder_only() {
        assert_eq!(pick_ollama_model(&names(&["gemma4:cloud", "qwen2.5-coder:7b"])), None);
        assert_eq!(
            pick_ollama_model(&names(&["qwen2.5-coder:7b", "qwen2.5:7b"])).as_deref(),
            Some("qwen2.5:7b")
        );
    }
}

/// Model, którego faktycznie użyjemy.
pub(crate) enum BackendChoice {
    Ollama(String),
    Gguf(PathBuf, &'static ModelSpec),
}

/// Wbudowany model, od którego zaczyna automat (asystent i tłumaczenie napisów). Po polsku Bielik 4.5B pisze
/// dużo lepiej niż Qwen 2.5 3B i nadąża na karcie (testy na Windows 2026-12-19/20); w innych językach
/// zostaje kolejność z listy.
pub(crate) fn best_gguf(language: &str) -> Option<&'static str> {
    (language == "pl").then_some("bielik-4.5b")
}

/// Wybór użytkownika ma pierwszeństwo. Gdy wybranego modelu nie ma (Ollama
/// wyłączona, plik usunięty), nie zmieści się w pamięci albo niczego nie wybrano — automat:
/// Ollama, potem GGUF (`gguf_first`, jeśli jest pobrany, inaczej pierwszy z listy, który się mieści).
pub(crate) fn choose_backend(
    app: &AppHandle,
    preferred: Option<&str>,
    ollama: Option<&[OllamaTagItem]>,
    gguf_first: Option<&str>,
    memory: &Memory,
) -> Option<BackendChoice> {
    choose_backend_in(models_dir(app).ok().as_deref(), preferred, ollama, gguf_first, memory)
}

/// Plik pobranego modelu GGUF.
fn installed_gguf(models: Option<&Path>, spec: &ModelSpec) -> Option<PathBuf> {
    let path = models?.join(spec.filename);
    is_model_file_valid(&path, spec).then_some(path)
}

/// Jak `choose_backend`, dla podanego katalogu modeli.
pub(crate) fn choose_backend_in(
    models: Option<&Path>,
    preferred: Option<&str>,
    ollama: Option<&[OllamaTagItem]>,
    gguf_first: Option<&str>,
    memory: &Memory,
) -> Option<BackendChoice> {
    let ollama_names: Vec<String> = ollama
        .unwrap_or_default()
        .iter()
        .filter(|m| memory.may_load(ollama_memory_gb(m.size)))
        .map(|m| m.name.clone())
        .collect();

    if let Some(id) = preferred {
        if let Some(name) = id.strip_prefix(OLLAMA_ID_PREFIX) {
            if ollama_names.iter().any(|n| n == name) {
                return Some(BackendChoice::Ollama(name.to_string()));
            }
        } else if let Some(spec) = AVAILABLE_LLM_MODELS.iter().find(|m| m.id == id && memory.may_load(m.memory_gb())) {
            if let Some(path) = installed_gguf(models, spec) {
                return Some(BackendChoice::Gguf(path, spec));
            }
        }
    }

    if let Some(name) = pick_ollama_model(&ollama_names) {
        return Some(BackendChoice::Ollama(name));
    }
    let first = AVAILABLE_LLM_MODELS.iter().filter(|m| Some(m.id) == gguf_first);
    let installed: Vec<(PathBuf, &'static ModelSpec)> = first
        .chain(AVAILABLE_LLM_MODELS)
        .filter_map(|spec| installed_gguf(models, spec).map(|path| (path, spec)))
        .collect();
    let pick = |ok: &dyn Fn(f32) -> bool| installed.iter().find(|(_, spec)| ok(spec.memory_gb())).cloned();
    pick(&|gb| memory.fits(gb))
        .or_else(|| pick(&|gb| memory.may_load(gb)))
        .map(|(path, spec)| BackendChoice::Gguf(path, spec))
}

/// Czy wybrany model jest na tym komputerze. Jeśli tak, a działa inny, wybrany był za duży.
pub(crate) fn is_available(app: &AppHandle, id: &str, ollama: Option<&[OllamaTagItem]>) -> bool {
    match id.strip_prefix(OLLAMA_ID_PREFIX) {
        Some(name) => ollama.unwrap_or_default().iter().any(|m| m.name == name),
        None => AVAILABLE_LLM_MODELS
            .iter()
            .find(|m| m.id == id)
            .is_some_and(|spec| installed_gguf(models_dir(app).ok().as_deref(), spec).is_some()),
    }
}

/// Błąd, gdy `choose_backend` nic nie wybrał: nie ma modelu albo żaden nie zmieści się w pamięci.
pub(crate) fn no_backend_error(app: &AppHandle) -> anyhow::Error {
    resolve_installed_llm(app, None).err().unwrap_or_else(|| {
        anyhow!("Pobrane modele AI są za duże dla pamięci tego komputera. Pobierz w Ustawieniach mniejszy, np. Qwen 2.5 3B.")
    })
}

#[tauri::command]
pub async fn check_llm_backend(
    app: AppHandle,
    language: String,
    preferred_llm_id: Option<String>,
) -> Result<LlmBackendStatus, String> {
    let tags = ollama_tags().await;
    let choice = choose_backend(&app, preferred_llm_id.as_deref(), tags.as_deref(), best_gguf(&language), &Memory { info: system_info(), extra_gb: 0.0 });
    let (ollama_model, sidecar_model_name, active_backend) = match &choice {
        Some(BackendChoice::Ollama(name)) => (Some(name.clone()), None, Some("ollama")),
        Some(BackendChoice::Gguf(_, spec)) => (None, Some(spec.name.to_string()), Some("llama.cpp")),
        None => (None, None, None),
    };
    Ok(LlmBackendStatus {
        ollama_running: tags.is_some(),
        ollama_model,
        sidecar_model_ready: resolve_installed_llm(&app, None).is_ok(),
        sidecar_model_name,
        active_backend: active_backend.map(String::from),
    })
}

/// Model z Ollamy do wyboru w interfejsie.
#[derive(Clone, Serialize)]
pub struct OllamaModelInfo {
    /// Identyfikator wyboru: `ollama:<nazwa>`.
    pub id: String,
    pub name: String,
    pub size_gb: f32,
    pub memory_gb: f32,
    pub fit: Fit,
}

/// Pamięć modelu z Ollamy: wagi + KV cache i bufory. Zmierzone na RX 5500 XT
/// przy num_ctx ~11k: Bielik 11B 6,7 GB → 9,2 GB, Qwen 2.5 7B 4,7 GB → 5,3 GB.
fn ollama_memory_gb(size_bytes: u64) -> f32 {
    let size_gb = size_bytes as f32 / (1024.0 * 1024.0 * 1024.0);
    size_gb * 1.2 + 0.8
}

#[tauri::command]
pub async fn list_ollama_models() -> Result<Vec<OllamaModelInfo>, String> {
    let sys = system_info();
    let models = ollama_tags().await.unwrap_or_default();
    Ok(models
        .into_iter()
        .filter(|m| is_usable_ollama_model(&m.name) && m.size > 0)
        .map(|m| {
            let memory_gb = ollama_memory_gb(m.size);
            OllamaModelInfo {
                id: format!("{OLLAMA_ID_PREFIX}{}", m.name),
                size_gb: m.size as f32 / (1024.0 * 1024.0 * 1024.0),
                memory_gb,
                fit: assess_fit(memory_gb, &sys),
                name: m.name,
            }
        })
        .collect())
}

#[tauri::command]
pub async fn cancel_summary(state: State<'_, SummarizeState>) -> Result<(), String> {
    state.cancel_current();
    Ok(())
}

fn system_prompt_for_mode(mode: &str, language: &str) -> &'static str {
    let is_pl = language == "pl";
    match (mode, is_pl) {
        ("question", true) => {
            "Jesteś asystentem odpowiadającym na pytania o transkrypcję nagrania. \
             Odpowiedz na pytanie użytkownika podane na końcu wiadomości wyłącznie na podstawie transkrypcji. \
             Jeśli transkrypcja nie zawiera odpowiedzi, napisz to wprost. Nie wymyślaj faktów. \
             Odpowiadaj zwięźle, w Markdown, z poprawną polską odmianą i nazwami własnymi."
        }
        ("question", false) => {
            "You are an assistant answering questions about a recording transcript. \
             Answer the user's question given at the end of the message using only the transcript. \
             If the transcript does not contain the answer, say so plainly. Do not invent facts. \
             Answer concisely in Markdown. Write in the same language as the question."
        }
        ("action_items", true) => {
            "Jesteś precyzyjnym asystentem analizującym transkrypcje spotkań i wykładów. \
             Wyciągnij z podanego tekstu kluczowe decyzje, wnioski, terminy oraz konkretną listę zadań do wykonania w formie czytelnych punktów Markdown. \
             Zachowaj poprawną polską fleksję i nazwy własne. Nie wymyślaj faktów spoza transkrypcji."
        }
        ("action_items", false) => {
            "You are a precise assistant analyzing meeting and lecture transcripts. \
             Extract key decisions, takeaways, deadlines, and concrete action items as clear Markdown bullet points. \
             Preserve proper nouns and do not invent information outside the transcript. Write in the same language as the transcript."
        }
        ("cleanup", true) => {
            "Jesteś redaktorem tekstu. Popraw interpunkcję, wielkie litery, oczywiste błędy rozpoznawania mowy (np. wstawki typu [Muzyka]) oraz podziel poniższą surową transkrypcję na logiczne akapity. \
             Zachowaj oryginalny sens, styl wypowiedzi i wszystkie fakty bez skracania treści."
        }
        ("cleanup", false) => {
            "You are a text editor. Fix punctuation, capitalization, obvious speech-to-text artifacts (such as [Music]), and organize the raw transcript into logical paragraphs. \
             Preserve the original meaning, tone, and all details without summarizing. Do not translate. Write in the same language as the transcript."
        }
        (_, true) => {
            "Jesteś ekspertem tworzącym zwięzłe, merytoryczne streszczenia transkrypcji. \
             Podsumuj poniższy tekst po polsku: zacznij od 2-3 zdań głównej tezy, a następnie wypisz najważniejsze zagadnienia w punktach Markdown. \
             Dbaj o poprawną polską odmianę i nazwy własne."
        }
        (_, false) => {
            "You are an expert summarizer. Summarize the following transcript concisely: start with a 2-3 sentence executive overview, followed by key points in Markdown bullets. Write in the same language as the transcript."
        }
    }
}

/// Katalogi z bibliotekami llama.cpp (bundle, `tauri dev`, obok binarki).
pub(crate) fn llama_lib_dirs(app: &AppHandle) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(res_dir) = app.path().resource_dir() {
        dirs.push(res_dir.join("resources").join("llama-libs"));
        dirs.push(res_dir.join("llama-libs"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            dirs.push(parent.join("llama-libs"));
            // Paczka MSIX: Windows nie szuka tam DLL w PATH, więc biblioteki leżą obok llama-server.exe.
            dirs.push(parent.to_path_buf());
        }
    }
    dirs.push(PathBuf::from("resources/llama-libs"));
    dirs.push(PathBuf::from("src-tauri/resources/llama-libs"));

    dirs.into_iter()
        .filter(|d| {
            ["libllama-server-impl.so", "libllama-server-impl.dylib", "llama-server-impl.dll"]
                .iter()
                .any(|lib| d.join(lib).exists())
        })
        .filter_map(|d| d.canonicalize().ok())
        .map(strip_verbatim_prefix)
        .collect()
}

/// Windows: `canonicalize` zwraca ścieżkę `\\?\C:\…`, której proces nie może użyć
/// jako katalogu roboczego. Na innych systemach nic nie zmienia.
fn strip_verbatim_prefix(path: PathBuf) -> PathBuf {
    if !cfg!(windows) {
        return path;
    }
    match path.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(rest) if !rest.starts_with("UNC") => PathBuf::from(rest),
        _ => path,
    }
}

/// Zmienne środowiskowe, dzięki którym sidecar znajdzie biblioteki llama.cpp.
/// Windows szuka DLL w PATH, Linux i macOS w *_LIBRARY_PATH.
pub(crate) fn llama_lib_env(lib_dirs: &[PathBuf]) -> Result<Vec<(&'static str, OsString)>> {
    let joined = std::env::join_paths(lib_dirs)?;
    if cfg!(windows) {
        let system = std::env::var_os("PATH").unwrap_or_default();
        let path = std::env::join_paths(
            lib_dirs.iter().cloned().chain(std::env::split_paths(&system)),
        )?;
        return Ok(vec![("PATH", path)]);
    }
    Ok(vec![("LD_LIBRARY_PATH", joined.clone()), ("DYLD_LIBRARY_PATH", joined)])
}

/// Wolny port na loopbacku (żeby nie trafić health-checkiem w cudzy serwer).
fn pick_free_port() -> Result<u16> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    Ok(listener.local_addr()?.port())
}

fn log_tail(log: &Mutex<String>) -> String {
    log.lock()
        .map(|s| {
            let chars: Vec<char> = s.chars().collect();
            chars[chars.len().saturating_sub(600)..].iter().collect()
        })
        .unwrap_or_default()
}

async fn wait_for_sidecar_health(
    base_url: &str,
    cancel_flag: &AtomicBool,
    terminated: &AtomicBool,
    stderr_log: &Mutex<String>,
) -> Result<()> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(500))
        .build()?;
    let health_url = format!("{base_url}/health");
    let deadline = tokio::time::Instant::now() + SIDECAR_STARTUP_TIMEOUT;

    while tokio::time::Instant::now() < deadline {
        if cancel_flag.load(Ordering::SeqCst) {
            return Err(anyhow!("Anulowano uruchamianie lokalnego silnika LLM."));
        }
        if terminated.load(Ordering::SeqCst) {
            return Err(anyhow!(
                "llama-server zakończył działanie podczas startu. Log: {}",
                log_tail(stderr_log)
            ));
        }
        // llama-server zwraca 503 w trakcie ładowania modelu, 200 gdy gotowy.
        if let Ok(resp) = client.get(&health_url).send().await {
            if resp.status().is_success() {
                return Ok(());
            }
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }

    Err(anyhow!(
        "Przekroczono czas oczekiwania na sidecar llama-server. Log: {}",
        log_tail(stderr_log)
    ))
}

/// Wersja darmowa po 3 pełnych użyciach: asystent dostaje tylko początek tekstu (ok. 3 minuty mowy).
pub const PREVIEW_CHARS: usize = 3000;

/// Początek tekstu do `max_chars` znaków, ucięty po ostatnim końcu zdania (`.`, `!`, `?`, `…`
/// przed białym znakiem); bez takiego miejsca: pełne `max_chars`. `None`, gdy cały tekst się mieści.
pub fn preview_text(text: &str, max_chars: usize) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max_chars {
        return None;
    }
    let end = (0..max_chars)
        .rev()
        .find(|&i| matches!(chars[i], '.' | '!' | '?' | '…') && chars[i + 1].is_whitespace())
        .map_or(max_chars, |i| i + 1);
    Some(chars[..end].iter().collect())
}

/// Wynik asystenta; `preview`: przetworzony tylko początek tekstu (wersja darmowa).
#[derive(Serialize)]
pub struct SummaryResult {
    pub text: String,
    /// Model, który odpowiedział, do oznaczenia treści z AI.
    pub model: String,
    pub preview: bool,
    /// Tylko „Redakcja”: długość wyniku w procentach oryginału, gdy model wyraźnie skrócił (< 100) albo wydłużył (> 100) tekst.
    pub cleanup_percent: Option<usize>,
}

#[tauri::command]
pub async fn summarize_transcript(
    app: AppHandle,
    state: State<'_, SummarizeState>,
    run_id: u64,
    text: String,
    mode: String,
    language: String,
    preferred_llm_id: Option<String>,
    device: Option<String>,
    question: Option<String>,
    history: Option<Vec<Exchange>>,
) -> Result<SummaryResult, String> {
    if text.trim().is_empty() {
        return Err("Brak tekstu transkrypcji do przetworzenia.".to_string());
    }
    let question = if mode == "question" {
        Some(clean_question(question.as_deref()).ok_or_else(|| "Wpisz pytanie do nagrania.".to_string())?)
    } else {
        None
    };
    let history = if question.is_some() { history.unwrap_or_default() } else { Vec::new() };

    let pro = license::current(&app).is_some();
    let usage = Usage::open(&app).ok();
    let continues = state.continues_conversation(&text, &history);
    let granted = if continues {
        Grant::Full
    } else {
        grant(pro, FREE_LIMITS_ENABLED, remaining_in(usage.as_ref(), Feature::Summarize))
    };
    let conversation = (question.is_some() && granted == Grant::Full).then(|| text.clone());
    let long = text.chars().count() > PREVIEW_CHARS;
    let (text, preview) = match (granted, preview_text(&text, PREVIEW_CHARS)) {
        (Grant::Preview, Some(short)) => (short, true),
        _ => (text, false),
    };
    let run = Run { app, cancel_flag: state.begin_run(), run_id };
    let (started, source) = (std::time::Instant::now(), text.clone());
    let result = summarize_inner(&run, text, mode.clone(), language, preferred_llm_id, device, question, &history).await;
    // Bez treści nagrania i odpowiedzi: same liczby, także w zwykłym wydaniu.
    let outcome = match &result {
        Ok((label, out, warned)) => format!(
            "{label}, wynik {} znaków ({}%), ostrzeżenie o długości: {}",
            out.chars().count(),
            kept_percent(&source, out),
            warned.map_or("nie".to_string(), |p| format!("tak, {p}%"))
        ),
        Err(_) => "błąd albo anulowano".to_string(),
    };
    log_event(
        &run.app,
        &format!("asystent: {mode}, tekst {} znaków, {} s, {outcome}", source.chars().count(), started.elapsed().as_secs()),
    );
    let (model, summary, cleanup_percent) = result.map_err(|e| e.to_string())?;
    // Użycie liczy się po udanym wyniku i tylko dla tekstu dłuższego niż podgląd.
    if !pro && FREE_LIMITS_ENABLED && granted == Grant::Full && long && !continues {
        if let Err(e) = usage.as_ref().map_or(Ok(()), |u| u.consume(Feature::Summarize)) {
            eprintln!("[usage] nie zapisano licznika: {e}");
        }
    }
    if let Some(text) = conversation {
        state.open_conversation(text);
    }
    Ok(SummaryResult { text: summary, model, preview, cleanup_percent })
}

/// llama-server z bibliotekami z paczki, jeszcze bez argumentów.
fn llama_command(app: &AppHandle) -> Result<Command> {
    let mut cmd = app
        .shell()
        .sidecar(SIDECAR_NAME)
        .map_err(|e| anyhow!("Nie można zainicjować sidecara llama-server: {e}"))?;
    let lib_dirs = llama_lib_dirs(app);
    if let Some(first) = lib_dirs.first() {
        // ggml ładuje backendy (CPU/Vulkan) dynamicznie m.in. z katalogu roboczego,
        // więc bez current_dir sidecar nie widzi żadnego urządzenia.
        cmd = cmd.current_dir(first);
        for (key, value) in llama_lib_env(&lib_dirs)? {
            cmd = cmd.env(key, value);
        }
    }
    Ok(cmd)
}

/// Kończy silnik AI razem z programem, także po wymuszonym zamknięciu. Bez tego llama-server zostawał
/// i trzymał kilka GB pamięci (Mac, 2026-12-26). Strażnik kończy się też sam, gdy skończy się silnik.
#[cfg(unix)]
fn end_with_app(server: u32) {
    match start_guard(std::process::id(), server) {
        // Czeka na strażnika, żeby nie został po nim proces zombie.
        Ok(mut guard) => drop(std::thread::spawn(move || guard.wait())),
        Err(e) => eprintln!("[llama] nie uruchomiono strażnika: {e}"),
    }
}

#[cfg(unix)]
fn start_guard(app: u32, server: u32) -> std::io::Result<std::process::Child> {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    let script = "while kill -0 $1 2>/dev/null && kill -0 $2 2>/dev/null; do sleep 2; done; kill -0 $1 2>/dev/null || kill -9 $2 2>/dev/null";
    Command::new("/bin/sh")
        .args(["-c", script, "sh", &app.to_string(), &server.to_string()])
        .current_dir("/")
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
}

/// Windows: zadanie (job), które system zamyka razem z programem, a z nim silnik AI.
#[cfg(windows)]
fn end_with_app(server: u32) {
    use std::sync::OnceLock;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE};
    // Uchwyt zostaje otwarty do końca programu: zamknięcie ostatniego uchwytu kończy procesy w zadaniu.
    static JOB: OnceLock<Option<usize>> = OnceLock::new();
    // SAFETY: struktura ma podany rozmiar, a uchwyty są sprawdzane i (poza zadaniem) zamykane.
    let job = JOB.get_or_init(|| unsafe {
        let job = CreateJobObjectW(None, PCWSTR::null()).ok()?;
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let size = std::mem::size_of_val(&limits) as u32;
        SetInformationJobObject(job, JobObjectExtendedLimitInformation, &limits as *const _ as *const _, size).ok()?;
        Some(job.0 as usize)
    });
    let Some(job) = *job else { return eprintln!("[llama] nie utworzono zadania") };
    // SAFETY: `job` to uchwyt utworzony wyżej i nigdy niezamykany.
    unsafe {
        if let Ok(process) = OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, false, server) {
            if let Err(e) = AssignProcessToJobObject(HANDLE(job as *mut _), process) {
                eprintln!("[llama] nie przypisano do zadania: {e}");
            }
            let _ = CloseHandle(process);
        }
    }
}

pub(crate) async fn spawn_sidecar(
    app: &AppHandle,
    cancel_flag: &AtomicBool,
    model_path: &std::path::Path,
    spec: &ModelSpec,
    device: Option<&str>,
) -> Result<(CommandChild, String, String)> {
    let model_path_str = model_path
        .to_str()
        .ok_or_else(|| anyhow!("Nieprawidłowa ścieżka UTF-8 do modelu LLM"))?
        .to_string();
    let port = pick_free_port()?;

    let list = if devices::needs_device_list(device) {
        let out = llama_command(app)?.args(["--list-devices"]).output().await?;
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))
    } else {
        String::new()
    };
    let cmd = llama_command(app)?
        .args([
            "-m",
            &model_path_str,
            "--host",
            "127.0.0.1",
            "--port",
            &port.to_string(),
            "-c",
            &SIDECAR_CTX_TOKENS.to_string(),
        ])
        .args(devices::llama_args(device, &list));

    let (mut rx, child) = cmd
        .spawn()
        .map_err(|e| anyhow!("Błąd uruchomienia llama-server: {e}"))?;
    end_with_app(child.pid());

    let stderr_log = Arc::new(Mutex::new(String::new()));
    let terminated = Arc::new(AtomicBool::new(false));
    {
        let stderr_log = stderr_log.clone();
        let terminated = terminated.clone();
        tauri::async_runtime::spawn(async move {
            while let Some(event) = rx.recv().await {
                match event {
                    CommandEvent::Stderr(bytes) | CommandEvent::Stdout(bytes) => {
                        if let Ok(mut log) = stderr_log.lock() {
                            log.push_str(&String::from_utf8_lossy(&bytes));
                            if log.len() > 64 * 1024 {
                                let cut = log.len() - 32 * 1024;
                                let cut = (cut..log.len()).find(|&i| log.is_char_boundary(i)).unwrap_or(0);
                                log.drain(..cut);
                            }
                        }
                    }
                    CommandEvent::Terminated(_) => {
                        terminated.store(true, Ordering::SeqCst);
                        break;
                    }
                    _ => {}
                }
            }
        });
    }

    let url = format!("http://127.0.0.1:{port}");
    if let Err(e) = wait_for_sidecar_health(&url, cancel_flag, &terminated, &stderr_log).await {
        let _ = child.kill();
        return Err(e);
    }

    Ok((child, url, spec.name.to_string()))
}

/// Dokąd wysyłać żądania czatu.
enum LlmBackend {
    /// Natywne API Ollamy (`/api/chat`) — pozwala ustawić `num_ctx`.
    /// Endpoint `/v1` Ollamy po cichu ucina prompt do ~2k tokenów.
    Ollama { model: String },
    /// Serwer zgodny z OpenAI (llama-server).
    OpenAi { base_url: String, model: String },
}

fn estimate_tokens(text: &str) -> usize {
    text.chars().count().div_ceil(CHARS_PER_TOKEN)
}

/// Ile tokenów zostawić na odpowiedź. Redakcja przepisuje cały fragment, więc
/// potrzebuje tyle, ile wejście — przy stałych 2048 Ollama ucinała jej wynik.
fn output_reserve(mode: &str, user: &str) -> usize {
    if mode == "cleanup" {
        estimate_tokens(user).max(OUTPUT_RESERVE_TOKENS)
    } else {
        OUTPUT_RESERVE_TOKENS
    }
}

/// num_ctx dopasowany do promptu i odpowiedzi, zaokrąglony w górę do 1024.
fn ctx_for(prompt_tokens: usize, output_tokens: usize) -> usize {
    let needed = prompt_tokens + output_tokens;
    needed.div_ceil(1024).saturating_mul(1024).clamp(4096, MAX_CTX_TOKENS)
}

/// Najmniejszy num_ctx wspólny dla wszystkich żądań jednego uruchomienia, a przy pytaniach dla całej rozmowy.
/// Inny num_ctx każe Ollamie wczytać model i przeczytać tekst od nowa (M1, 9 tys. znaków: 21 s zamiast 2 s).
fn run_ctx(mode: &str, chunks: &[String], question: bool) -> usize {
    let longest = chunks.iter().max_by_key(|c| c.chars().count()).map_or("", String::as_str);
    let talk = if question { CONVERSATION_RESERVE_TOKENS } else { 0 };
    ctx_for(estimate_tokens(longest) + PROMPT_RESERVE_TOKENS + talk, output_reserve(mode, longest))
}

/// „Redakcja” ma zachować całą treść. Poniżej tego udziału znaków uznajemy, że model streścił część.
const CLEANUP_MIN_KEPT_PERCENT: usize = 75;
/// Powyżej tego udziału uznajemy, że model dopisał treść (Bielik 4.5B na krótkich tekstach: 157% i 399%, zwykle do 107%).
const CLEANUP_MAX_KEPT_PERCENT: usize = 130;

/// Ile procent znaków (bez odstępów, które redakcja zmienia) zostało z oryginału.
fn kept_percent(source: &str, output: &str) -> usize {
    let count = |s: &str| s.chars().filter(|c| !c.is_whitespace()).count();
    match count(source) {
        0 => 100,
        n => count(output) * 100 / n,
    }
}

/// Długość wyniku w procentach oryginału, gdy choć jedna część (oryginał, wynik) została wyraźnie skrócona albo wydłużona.
/// Części osobno, bo w średniej długiego nagrania jedna zmieniona część by zniknęła. Utrata treści ma pierwszeństwo.
fn cleanup_percent(parts: &[(&str, &str)]) -> Option<usize> {
    let shortened = parts.iter().any(|(src, out)| kept_percent(src, out) < CLEANUP_MIN_KEPT_PERCENT);
    let lengthened = parts.iter().any(|(src, out)| kept_percent(src, out) > CLEANUP_MAX_KEPT_PERCENT);
    let (src, out): (Vec<&str>, Vec<&str>) = parts.iter().copied().unzip();
    let total = kept_percent(&src.concat(), &out.concat());
    // Pozostałe części mogą wyrównać średnią; kierunek zmiany musi zostać czytelny.
    if shortened {
        Some(total.min(99))
    } else if lengthened {
        Some(total.max(101))
    } else {
        None
    }
}

/// Dzieli tekst na części ≤ `max_chars`, preferując granice zdań. Reszta, która się mieści, zostaje w całości.
fn split_into_chunks(text: &str, max_chars: usize) -> Vec<String> {
    let mut chunks = Vec::new();
    let mut current = String::new();
    let mut current_len = 0usize;
    // Znaki pozostałe do końca tekstu, razem ze spacją przed każdym słowem.
    let mut rest: usize = text.split_whitespace().map(|w| w.chars().count() + 1).sum();

    for word in text.split_whitespace() {
        let word_len = word.chars().count();
        rest -= word_len + 1;
        if current_len > 0 && current_len + 1 + word_len > max_chars {
            chunks.push(std::mem::take(&mut current));
            current_len = 0;
        }
        if current_len > 0 {
            current.push(' ');
            current_len += 1;
        }
        current.push_str(word);
        current_len += word_len;

        // Koniec zdania w ostatnich 15% części — dobry moment na cięcie.
        let ends_sentence = word.ends_with(['.', '!', '?', '…']);
        if ends_sentence && current_len >= max_chars * 85 / 100 && current_len + rest > max_chars {
            chunks.push(std::mem::take(&mut current));
            current_len = 0;
        }
    }
    if !current.trim().is_empty() {
        chunks.push(current);
    }
    chunks
}

fn chunk_prompt(mode: &str, is_pl: bool, idx: usize, total: usize) -> String {
    match (mode, is_pl) {
        ("action_items", true) => format!(
            "Poniżej fragment {idx}/{total} dłuższej transkrypcji. Wypisz w punktach Markdown wszystkie decyzje, \
             wnioski, terminy i zadania do wykonania z tego fragmentu. Nie wymyślaj faktów."
        ),
        ("action_items", false) => format!(
            "Below is part {idx}/{total} of a longer transcript. List all decisions, takeaways, deadlines and \
             action items from this part as Markdown bullets. Do not invent facts. Write in the same language as the transcript."
        ),
        (_, true) => format!(
            "Poniżej fragment {idx}/{total} dłuższej transkrypcji. Sporządź zwięzłe notatki w punktach Markdown \
             z najważniejszymi informacjami, faktami i nazwami własnymi z tego fragmentu. Pisz po polsku."
        ),
        (_, false) => format!(
            "Below is part {idx}/{total} of a longer transcript. Write concise Markdown bullet notes with the key \
             information, facts and proper nouns from this part. Write in the same language as the transcript."
        ),
    }
}

/// „Własne pytanie”, długi tekst: z każdej części tylko to, co dotyczy pytania.
fn question_chunk_prompt(question: &str, earlier: &str, is_pl: bool, idx: usize, total: usize) -> String {
    let prompt = if is_pl {
        format!(
            "Poniżej fragment {idx}/{total} dłuższej transkrypcji. Wypisz w punktach Markdown wszystkie informacje \
             z tego fragmentu, które pomogą odpowiedzieć na pytanie: „{question}”. Jeśli nic go nie dotyczy, \
             napisz tylko „brak”. Nie odpowiadaj jeszcze na pytanie i nie wymyślaj faktów."
        )
    } else {
        format!(
            "Below is part {idx}/{total} of a longer transcript. List as Markdown bullets all information from this \
             part that helps answer the question: \"{question}\". If nothing is relevant, write only \"none\". \
             Do not answer the question yet and do not invent facts. Write in the same language as the transcript."
        )
    };
    if earlier.is_empty() { prompt } else { format!("{prompt}\n\n{earlier}") }
}

/// Ile ostatnich wymian dostaje model i ile znaków z każdej odpowiedzi: razem z częścią transkrypcji
/// i miejscem na odpowiedź muszą się zmieścić w `SIDECAR_CTX_TOKENS`.
const HISTORY_EXCHANGES: usize = 3;
const HISTORY_ANSWER_CHARS: usize = 1000;

/// Ostatnie wymiany rozmowy jako tekst dla modelu; pusty, gdy to pierwsze pytanie.
fn history_text(history: &[Exchange], is_pl: bool) -> String {
    if history.is_empty() {
        return String::new();
    }
    let (intro, q_label, a_label) = if is_pl {
        ("Wcześniejsza rozmowa, tylko po to, żeby zrozumieć pytanie. Odpowiedzi mogą zawierać błędy: \
          gdy różnią się od transkrypcji, ważniejsza jest transkrypcja.", "Pytanie", "Odpowiedź")
    } else {
        ("Earlier conversation, only to help you understand the question. The answers may contain mistakes: \
          if they differ from the transcript, trust the transcript.", "Question", "Answer")
    };
    let mut out = intro.to_string();
    for e in &history[history.len().saturating_sub(HISTORY_EXCHANGES)..] {
        let question = clean_question(Some(&e.question)).unwrap_or_default();
        let answer: String = e.answer.trim().chars().take(HISTORY_ANSWER_CHARS).collect();
        out.push_str(&format!("\n{q_label}: {question}\n{a_label}: {answer}"));
    }
    out
}

/// „Własne pytanie”: pytanie idzie na koniec wiadomości, po transkrypcji albo notatkach i wcześniejszej rozmowie.
fn with_question(user: &str, question: &str, earlier: &str, is_pl: bool) -> String {
    let label = if is_pl { "Pytanie" } else { "Question" };
    let earlier = if earlier.is_empty() { String::new() } else { format!("{earlier}\n\n---\n") };
    format!("{user}\n\n---\n{earlier}{label}: {question}")
}

/// Najdłuższe pytanie (znaki); dłuższe jest ucinane.
pub const MAX_QUESTION_CHARS: usize = 500;

/// Pytanie bez białych znaków na brzegach, ucięte do `MAX_QUESTION_CHARS`; `None`, gdy puste.
fn clean_question(question: Option<&str>) -> Option<String> {
    let q = question?.trim();
    (!q.is_empty()).then(|| q.chars().take(MAX_QUESTION_CHARS).collect::<String>().trim_end().to_string())
}

/// Prompt dla rundy pośredniej: kilka notatek → jedne krótsze notatki.
fn merge_notes_prompt(is_pl: bool) -> &'static str {
    if is_pl {
        "Poniżej notatki z kilku kolejnych fragmentów jednej transkrypcji. Połącz je w jedne zwięzłe notatki \
         w punktach Markdown. Zachowaj wszystkie istotne fakty, decyzje, terminy, zadania i nazwy własne. \
         Nie wymyślaj faktów. Pisz po polsku."
    } else {
        "Below are notes from several consecutive parts of one transcript. Merge them into one concise set of \
         Markdown bullet notes. Keep all key facts, decisions, deadlines, action items and proper nouns. \
         Do not invent facts. Write in the same language as the transcript."
    }
}

const NOTES_SEPARATOR: &str = "\n\n";

/// Dzieli notatki (zachowując kolejność) na grupy, których sklejona długość
/// mieści się w `max_chars`. Notatka dłuższa niż limit trafia do grupy sama.
fn group_notes(notes: &[String], max_chars: usize) -> Vec<Vec<String>> {
    let mut groups: Vec<Vec<String>> = Vec::new();
    let mut current: Vec<String> = Vec::new();
    let mut current_len = 0usize;
    for note in notes {
        let len = note.chars().count();
        let extra = if current.is_empty() { len } else { NOTES_SEPARATOR.len() + len };
        if !current.is_empty() && current_len + extra > max_chars {
            groups.push(std::mem::take(&mut current));
            current_len = 0;
        }
        current_len += if current.is_empty() { len } else { NOTES_SEPARATOR.len() + len };
        current.push(note.clone());
    }
    if !current.is_empty() {
        groups.push(current);
    }
    groups
}

fn joined_chars(notes: &[String]) -> usize {
    notes.iter().map(|n| n.chars().count()).sum::<usize>()
        + NOTES_SEPARATOR.len() * notes.len().saturating_sub(1)
}

fn combine_intro(is_pl: bool, total: usize) -> String {
    if is_pl {
        format!("Poniżej notatki z {total} kolejnych fragmentów jednej transkrypcji. Na ich podstawie wykonaj zadanie dla całości.\n\n")
    } else {
        format!("Below are notes from {total} consecutive parts of one transcript. Use them to complete the task for the whole transcript.\n\n")
    }
}

/// Zwraca (model, wynik, ile procent zostało przy skróceniu).
async fn summarize_inner(
    run: &Run,
    text: String,
    mode: String,
    language: String,
    preferred_llm_id: Option<String>,
    device: Option<String>,
    question: Option<String>,
    history: &[Exchange],
) -> Result<(String, String, Option<usize>)> {
    let mut sidecar_child: Option<CommandChild> = None;

    let tags = ollama_tags().await;
    let choice = choose_backend(&run.app, preferred_llm_id.as_deref(), tags.as_deref(), best_gguf(&language), &Memory { info: system_info(), extra_gb: 0.0 });
    let (backend, backend_label) = match choice {
        Some(BackendChoice::Ollama(ollama_model)) => {
            let label = format!("Ollama ({ollama_model})");
            (LlmBackend::Ollama { model: ollama_model }, label)
        }
        Some(BackendChoice::Gguf(path, spec)) => {
            let (child, url, name) = spawn_sidecar(&run.app, &run.cancel_flag, &path, spec, device.as_deref()).await?;
            sidecar_child = Some(child);
            let label = format!("llama.cpp ({name})");
            (LlmBackend::OpenAi { base_url: url, model: name }, label)
        }
        // Ten sam komunikat co przy braku modelu GGUF (zawiera ścieżkę katalogu).
        None => return Err(no_backend_error(&run.app)),
    };

    let result = run_pipeline(run, &backend, &backend_label, &mode, &language, &text, question.as_deref(), history).await;

    if let Some(child) = sidecar_child.take() {
        let _ = child.kill();
    }

    run.emit_chunk("", true, &backend_label);
    let (output, warned) = result?;
    if output.trim().is_empty() {
        return Err(anyhow!(
            "Model {backend_label} zwrócił pustą odpowiedź. Spróbuj ponownie lub wybierz inny model."
        ));
    }
    Ok((backend_label, output, warned))
}

/// Krótki tekst: jedno żądanie. Długi: części → (notatki → łączenie) lub
/// (redakcja części po kolei i sklejenie).
async fn run_pipeline(
    run: &Run,
    backend: &LlmBackend,
    backend_label: &str,
    mode: &str,
    language: &str,
    text: &str,
    question: Option<&str>,
    history: &[Exchange],
) -> Result<(String, Option<usize>)> {
    let is_pl = language == "pl";
    let earlier = history_text(history, is_pl);
    let system = system_prompt_for_mode(mode, language);
    // Ostatnie żądanie (cały tekst albo notatki) dostaje pytanie na końcu.
    let final_user = |user: &str| match question {
        Some(q) => with_question(user, q, &earlier, is_pl),
        None => user.to_string(),
    };

    let chunks = split_into_chunks(text, CHUNK_TOKENS * CHARS_PER_TOKEN);
    let total = chunks.len();
    let min_ctx = run_ctx(mode, &chunks, question.is_some());

    if total <= 1 {
        let reserve = output_reserve(mode, text);
        let out = chat(run, backend, backend_label, system, &final_user(text), reserve, min_ctx, true).await?;
        let warned = if mode == "cleanup" { cleanup_percent(&[(text, &out)]) } else { None };
        return Ok((out, warned));
    }

    if mode == "cleanup" {
        // Redakcja ma nie skracać tekstu: każda część trafia do wyniku, a wyraźną zmianę długości zgłaszamy.
        let mut out = String::new();
        let mut parts = Vec::with_capacity(total);
        for (i, chunk) in chunks.iter().enumerate() {
            run.emit_progress("chunk", i + 1, total);
            if i > 0 {
                out.push_str("\n\n");
                run.emit_chunk("\n\n", false, backend_label);
            }
            let reserve = output_reserve(mode, chunk);
            let part = chat(run, backend, backend_label, system, chunk, reserve, min_ctx, true).await?;
            out.push_str(part.trim());
            parts.push(part);
        }
        let pairs: Vec<(&str, &str)> =
            chunks.iter().map(String::as_str).zip(parts.iter().map(String::as_str)).collect();
        let warned = cleanup_percent(&pairs);
        return Ok((out, warned));
    }

    let mut notes = Vec::with_capacity(total);
    for (i, chunk) in chunks.iter().enumerate() {
        run.emit_progress("chunk", i + 1, total);
        let prompt = match question {
            Some(q) => question_chunk_prompt(q, &earlier, is_pl, i + 1, total),
            None => chunk_prompt(mode, is_pl, i + 1, total),
        };
        let note =
            chat(run, backend, backend_label, &prompt, chunk, OUTPUT_RESERVE_TOKENS, min_ctx, false).await?;
        notes.push(format!("### {} {}/{}\n{}", if is_pl { "Fragment" } else { "Part" }, i + 1, total, note.trim()));
    }

    // Notatki z bardzo długiego nagrania mogą nie zmieścić się w kontekście
    // (sidecar zwróciłby błąd, Ollama po cichu ucięłaby początek) — scalamy je
    // w rundach, aż całość zmieści się w budżecie jednej części.
    let budget_chars = CHUNK_TOKENS * CHARS_PER_TOKEN;
    while notes.len() > 1 && joined_chars(&notes) > budget_chars {
        let groups = group_notes(&notes, budget_chars);
        if groups.len() >= notes.len() {
            break; // Każda notatka sama przekracza limit — scalanie nic nie da.
        }
        let merge_prompt = merge_notes_prompt(is_pl);
        let group_count = groups.len();
        let mut merged = Vec::with_capacity(group_count);
        for (i, group) in groups.iter().enumerate() {
            run.emit_progress("combine", i + 1, group_count);
            let note = chat(
                run,
                backend,
                backend_label,
                merge_prompt,
                &group.join(NOTES_SEPARATOR),
                OUTPUT_RESERVE_TOKENS,
                min_ctx,
                false,
            )
            .await?;
            merged.push(format!(
                "### {} {}/{}\n{}",
                if is_pl { "Część" } else { "Section" },
                i + 1,
                group_count,
                note.trim()
            ));
        }
        notes = merged;
    }

    run.emit_progress("combine", total, total);
    let combined = format!("{}{}", combine_intro(is_pl, notes.len()), notes.join(NOTES_SEPARATOR));
    let out = chat(run, backend, backend_label, system, &final_user(&combined), OUTPUT_RESERVE_TOKENS, min_ctx, true).await?;
    Ok((out, None))
}

/// Jedno żądanie czatu ze strumieniowaniem. `emit` = wysyłaj fragmenty do UI.
async fn chat(
    run: &Run,
    backend: &LlmBackend,
    backend_label: &str,
    system: &str,
    user: &str,
    output_tokens: usize,
    min_ctx: usize,
    emit: bool,
) -> Result<String> {
    if run.is_cancelled() {
        return Err(cancelled_error());
    }

    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        // Ładowanie dużego modelu + prefill długiego fragmentu na CPU/GPU.
        .read_timeout(Duration::from_secs(600))
        .build()?;

    let num_ctx = ctx_for(estimate_tokens(system) + estimate_tokens(user), output_tokens).max(min_ctx);
    let messages = json!([
        { "role": "system", "content": system },
        { "role": "user", "content": user }
    ]);

    let (url, payload, ollama_native) = match backend {
        LlmBackend::Ollama { model } => (
            format!("{OLLAMA_BASE_URL}/api/chat"),
            json!({
                "model": model,
                "stream": true,
                "messages": messages,
                "options": { "temperature": 0.2, "num_ctx": num_ctx, "num_predict": output_tokens + THINKING_RESERVE_TOKENS }
            }),
            true,
        ),
        LlmBackend::OpenAi { base_url, model } => (
            format!("{base_url}/v1/chat/completions"),
            json!({
                "model": model,
                "stream": true,
                "temperature": 0.2,
                "max_tokens": output_tokens,
                "messages": messages
            }),
            false,
        ),
    };

    // Porzucenie żądania zamyka połączenie — serwer LLM przerywa generowanie.
    let resp = tokio::select! {
        r = client.post(url).json(&payload).send() => {
            r.map_err(|e| anyhow!("Błąd połączenia z lokalnym LLM: {e}"))?
        }
        _ = until_cancelled(&run.cancel_flag) => return Err(cancelled_error()),
    };

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(anyhow!("Serwer LLM zwrócił błąd {status}: {body}"));
    }

    let mut full_output = String::new();
    // Bufor bajtowy: chunk HTTP może przeciąć znak UTF-8 (polskie litery).
    let mut line_buf: Vec<u8> = Vec::new();
    let mut stream = resp.bytes_stream();

    loop {
        let next = tokio::select! {
            n = stream.next() => n,
            _ = until_cancelled(&run.cancel_flag) => return Err(cancelled_error()),
        };
        let Some(chunk) = next else { break };
        let chunk = chunk.map_err(|e| anyhow!("Błąd strumienia odpowiedzi: {e}"))?;
        line_buf.extend_from_slice(&chunk);

        while let Some(newline_idx) = line_buf.iter().position(|&b| b == b'\n') {
            let line_bytes: Vec<u8> = line_buf.drain(..=newline_idx).collect();
            let line = String::from_utf8_lossy(&line_bytes);
            let line = line.trim();
            if line.is_empty() {
                continue;
            }

            let piece = if ollama_native {
                parse_ollama_line(line)?
            } else {
                match parse_openai_sse_line(line) {
                    SseLine::Done => return Ok(full_output),
                    SseLine::Delta(d) => Some(d),
                    SseLine::Skip => None,
                }
            };

            if let Some(delta) = piece {
                if !delta.is_empty() {
                    full_output.push_str(&delta);
                    if emit {
                        run.emit_chunk(&delta, false, backend_label);
                    }
                    // Wyjście z funkcji zamyka połączenie, więc serwer przestaje generować.
                    if let Some(keep) = looped_tail(&full_output, user) {
                        full_output.truncate(keep);
                        return Ok(full_output);
                    }
                }
            }
        }
    }

    Ok(full_output)
}

/// Najdłuższy fragment, którego powtarzanie wykrywamy, i najkrótszy powtarzany ciąg uznawany za zapętlenie.
const LOOP_MAX_UNIT_CHARS: usize = 400;
const LOOP_MIN_CHARS: usize = 200;

/// Mały model potrafi powtarzać jedno zdanie bez końca (Bielik na trzech zdaniach, Windows 2026-12-20).
/// Gdy odpowiedź kończy się tym samym fragmentem co najmniej 4 razy z rzędu, zwraca liczbę bajtów do
/// zachowania: tekst z jednym wystąpieniem. Powtórzenia z `source` (redakcja przepisuje tekst) zostają,
/// także gdy model zmienił w nich interpunkcję albo wielkość liter.
fn looped_tail(output: &str, source: &str) -> Option<usize> {
    const REPEATS: usize = 4;
    let tail: Vec<(usize, char)> =
        output.char_indices().rev().take((LOOP_MAX_UNIT_CHARS * REPEATS).max(LOOP_MIN_CHARS)).collect();
    for unit in 1..=LOOP_MAX_UNIT_CHARS {
        let needed = (unit * REPEATS).max(LOOP_MIN_CHARS);
        if tail.len() < needed {
            break;
        }
        if (unit..needed).any(|i| tail[i].1 != tail[i - unit].1) {
            continue;
        }
        // `tail` biegnie od końca: znak `needed - 1` to początek powtórzeń, `needed - unit` zaczyna drugie.
        let keep = tail[needed - unit].0 + tail[needed - unit].1.len_utf8();
        let letters = |s: &str| -> String { s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() };
        let twice = letters(&output[tail[needed - 1].0..keep]).repeat(2);
        if !twice.is_empty() && letters(source).contains(&twice) {
            return None;
        }
        return Some(keep);
    }
    None
}

/// Linia NDJSON z `/api/chat` Ollamy.
fn parse_ollama_line(line: &str) -> Result<Option<String>> {
    let Ok(parsed) = serde_json::from_str::<serde_json::Value>(line) else {
        return Ok(None);
    };
    if let Some(err) = parsed["error"].as_str() {
        return Err(anyhow!("Ollama zwróciła błąd: {err}"));
    }
    Ok(parsed["message"]["content"].as_str().map(String::from))
}

enum SseLine {
    Delta(String),
    Done,
    Skip,
}

/// Linia SSE z `/v1/chat/completions` (llama-server).
fn parse_openai_sse_line(line: &str) -> SseLine {
    let Some(data) = line.strip_prefix("data:") else {
        return SseLine::Skip;
    };
    let data = data.trim();
    if data == "[DONE]" {
        return SseLine::Done;
    }
    serde_json::from_str::<serde_json::Value>(data)
        .ok()
        .and_then(|v| v["choices"][0]["delta"]["content"].as_str().map(String::from))
        .map(SseLine::Delta)
        .unwrap_or(SseLine::Skip)
}

#[cfg(test)]
mod pipeline_tests {
    #[test]
    fn english_prompts_keep_the_transcript_language() {
        const KEEP: &str = "Write in the same language as the transcript.";
        for mode in ["summary", "action_items", "cleanup"] {
            assert!(system_prompt_for_mode(mode, "de").contains(KEEP), "{mode}");
            assert!(chunk_prompt(mode, false, 1, 2).contains(KEEP), "{mode}");
            assert!(!system_prompt_for_mode(mode, "pl").contains(KEEP), "{mode}");
        }
        assert!(merge_notes_prompt(false).contains(KEEP));
    }

    #[test]
    fn question_mode_puts_the_question_into_prompts() {
        let q = "Jakie terminy padły?";
        assert!(question_chunk_prompt(q, "", true, 1, 3).contains(q));
        assert!(question_chunk_prompt(q, "", false, 2, 3).contains("Write in the same language as the transcript."));
        assert!(with_question("tekst", q, "", true).ends_with(&format!("Pytanie: {q}")));
        assert!(with_question("text", "When?", "", false).ends_with("Question: When?"));
        assert_ne!(system_prompt_for_mode("question", "pl"), system_prompt_for_mode("summary", "pl"));
        assert_ne!(system_prompt_for_mode("question", "en"), system_prompt_for_mode("summary", "en"));
    }

    fn exchange(question: &str, answer: &str) -> Exchange {
        Exchange { question: question.into(), answer: answer.into() }
    }

    #[test]
    fn follow_up_sees_the_last_exchanges() {
        assert_eq!(history_text(&[], true), "");
        let all: Vec<Exchange> = (1..=4).map(|i| exchange(&format!("pytanie{i}"), &format!("odpowiedź{i}"))).collect();
        let earlier = history_text(&all, true);
        assert!(!earlier.contains("pytanie1") && earlier.contains("Pytanie: pytanie2\nOdpowiedź: odpowiedź2"));
        assert!(earlier.ends_with("Odpowiedź: odpowiedź4"));
        let user = with_question("tekst", "A kto?", &earlier, true);
        assert!(user.starts_with("tekst") && user.contains("odpowiedź4") && user.ends_with("Pytanie: A kto?"));
        assert!(question_chunk_prompt("A kto?", &earlier, true, 1, 3).contains("odpowiedź4"));
    }

    #[test]
    fn longest_conversation_fits_the_model_context() {
        let long = exchange(&"ż".repeat(9000), &"ż".repeat(9000));
        let earlier = history_text(&vec![long; 9], true);
        let question = "ż".repeat(MAX_QUESTION_CHARS);
        let chunk = "ż".repeat(CHUNK_TOKENS * CHARS_PER_TOKEN);
        let last = estimate_tokens(system_prompt_for_mode("question", "pl")) + estimate_tokens(&with_question(&chunk, &question, &earlier, true));
        let part = estimate_tokens(&question_chunk_prompt(&question, &earlier, true, 1, 9)) + estimate_tokens(&chunk);
        assert!(last.max(part) + OUTPUT_RESERVE_TOKENS <= SIDECAR_CTX_TOKENS);
    }

    #[test]
    fn only_follow_ups_about_the_same_text_continue_a_conversation() {
        let state = SummarizeState::default();
        let history = [exchange("Kto?", "Anna")];
        assert!(!state.continues_conversation("nagranie", &history));
        state.open_conversation("nagranie".into());
        assert!(state.continues_conversation("nagranie", &history));
        assert!(!state.continues_conversation("nagranie", &[]));
        assert!(!state.continues_conversation("inne nagranie", &history));
    }

    #[test]
    fn question_is_trimmed_and_limited() {
        assert_eq!(clean_question(None), None);
        assert_eq!(clean_question(Some("   ")), None);
        assert_eq!(clean_question(Some("  Kto mówił?  ")).as_deref(), Some("Kto mówił?"));
        let long = "ż".repeat(MAX_QUESTION_CHARS + 50);
        assert_eq!(clean_question(Some(&long)).unwrap().chars().count(), MAX_QUESTION_CHARS);
    }

    #[test]
    fn languages_other_than_polish_get_english_prompts() {
        for mode in ["summary", "action_items", "cleanup"] {
            assert_eq!(system_prompt_for_mode(mode, "de"), system_prompt_for_mode(mode, "en"), "{mode}");
            assert_ne!(system_prompt_for_mode(mode, "pl"), system_prompt_for_mode(mode, "en"), "{mode}");
        }
    }

    #[test]
    fn preview_cuts_at_last_sentence_end_within_limit() {
        let t = format!("{}. Drugie zdanie ciągnie się dalej", "a".repeat(20));
        assert_eq!(preview_text(&t, 30).as_deref(), Some(format!("{}.", "a".repeat(20)).as_str()));
        assert_eq!(preview_text("Krótkie.", 3000), None);
        assert_eq!(preview_text("Pytanie? Tak! Dalej bez końca zdania", 20).as_deref(), Some("Pytanie? Tak!"));
    }

    #[test]
    fn preview_without_sentence_end_cuts_on_char_boundary() {
        let t = "ż".repeat(5000);
        let p = preview_text(&t, 3000).unwrap();
        assert_eq!(p.chars().count(), 3000);
        assert_eq!(preview_text(&"ż".repeat(3000), 3000), None);
    }

    #[test]
    fn dot_inside_number_is_not_a_sentence_end() {
        assert_eq!(preview_text("Kwota 3.50 zł i dalej tekst bez kropki", 20).as_deref(), Some("Kwota 3.50 zł i dale"));
    }

    use super::*;

    #[test]
    fn new_run_cancels_previous_and_keeps_own_flag() {
        let state = SummarizeState::default();
        let first = state.begin_run();
        let second = state.begin_run();
        assert!(first.load(Ordering::SeqCst), "nowe uruchomienie anuluje poprzednie");
        assert!(!second.load(Ordering::SeqCst));
        // Kolejne uruchomienie nie może „odanulować” starego zadania.
        let third = state.begin_run();
        assert!(first.load(Ordering::SeqCst) && second.load(Ordering::SeqCst));
        state.cancel_current();
        assert!(third.load(Ordering::SeqCst));
    }

    #[test]
    fn looping_answer_is_cut_to_one_repeat() {
        let start = "Autor mówi o pociągu. ";
        let unit = "(zatrzymuje się, by podkreślić) ";
        // Jak w strumieniu: wykrycie następuje w trakcie, a wynik ma jedno pełne powtórzenie.
        let mut out = start.to_string();
        let keep = (0..1000)
            .find_map(|i| {
                out.push(unit.chars().nth(i % unit.chars().count()).unwrap());
                looped_tail(&out, "Pociąg stanął.")
            })
            .expect("zapętlenie wykryte");
        assert!(out.chars().count() < start.chars().count() + 8 * unit.chars().count());
        let kept = &out[..keep];
        assert!(kept.starts_with(start), "{kept}");
        assert!(kept.matches("zatrzymuje").count() <= 4, "{kept}");
        assert_eq!(looped_tail(kept, "Pociąg stanął."), None);
    }

    #[test]
    fn normal_answers_and_repeats_from_the_source_are_kept() {
        let list: String = (1..60).map(|i| format!("- Punkt {i}: ustalono termin i osobę odpowiedzialną.\n")).collect();
        assert_eq!(looped_tail(&list, ""), None);
        assert_eq!(looped_tail("| --- | --- | --- |", ""), None);
        assert_eq!(looped_tail("", ""), None);
        // Refren w nagraniu: redakcja ma go przepisać, także z poprawioną interpunkcją.
        let sung = "la la hej sokoły omijajcie góry lasy doły ".repeat(8);
        let edited = "La la, hej sokoły, omijajcie góry, lasy, doły. ".repeat(8);
        assert_eq!(looped_tail(&edited, &sung), None);
        assert!(looped_tail(&edited, "inny tekst").is_some());
    }

    #[test]
    fn notes_are_grouped_in_order_within_budget() {
        let notes: Vec<String> = (0..20).map(|i| format!("{i}:{}", "x".repeat(900))).collect();
        let groups = group_notes(&notes, 3_000);
        assert!(groups.len() > 1 && groups.len() < notes.len());
        for g in &groups {
            assert!(joined_chars(g) <= 3_000);
        }
        let flat: Vec<String> = groups.into_iter().flatten().collect();
        assert_eq!(flat, notes, "kolejność i komplet notatek zachowane");
    }

    #[test]
    fn oversized_note_gets_own_group() {
        let notes = vec!["a".repeat(50), "b".repeat(5_000), "c".repeat(50)];
        let groups = group_notes(&notes, 1_000);
        assert_eq!(groups.len(), 3);
        assert_eq!(joined_chars(&notes), 50 + 5_000 + 50 + 2 * NOTES_SEPARATOR.len());
    }

    #[test]
    fn short_text_is_one_chunk() {
        assert_eq!(split_into_chunks("Ala ma kota. Kot ma Alę.", 1000).len(), 1);
    }

    #[test]
    fn text_that_fits_is_not_cut_early() {
        let sentence = "To jest zdanie testowe o kocie w butach. ";
        // 85–100% limitu: wcześniej osobna część na sam koniec tekstu.
        let nearly_full = sentence.repeat(10_000 / 41);
        assert!(nearly_full.trim().chars().count() > 9_900);
        assert_eq!(split_into_chunks(&nearly_full, 10_000), [nearly_full.trim()]);
        // Ostatnia część długiego tekstu też nie jest cięta, gdy się mieści.
        let long = sentence.repeat(18_000 / 41);
        let chunks = split_into_chunks(&long, 10_000);
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks.join(" "), long.trim());
        // Co do znaku: tyle, ile limit, jest całością, znak więcej już nie.
        let words = |n: usize| "aaaa ".repeat(18) + &"b".repeat(n);
        assert_eq!(split_into_chunks(&words(10), 100).len(), 1);
        assert_eq!(split_into_chunks(&words(11), 100).len(), 2);
    }

    #[test]
    fn context_stays_the_same_for_the_whole_conversation() {
        let long = exchange(&"ż".repeat(9000), &"ż".repeat(9000));
        let question = "ż".repeat(MAX_QUESTION_CHARS);
        for text in [&"ż".repeat(900), &"słowo. ".repeat(1_290), &"słowo. ".repeat(6_000)] {
            let chunks = split_into_chunks(text, CHUNK_TOKENS * CHARS_PER_TOKEN);
            let ctx = run_ctx("question", &chunks, true);
            assert!(ctx <= SIDECAR_CTX_TOKENS);
            for lang in ["pl", "en"] {
                let is_pl = lang == "pl";
                for history in [vec![], vec![long.clone(); 9]] {
                    let earlier = history_text(&history, is_pl);
                    for chunk in &chunks {
                        let part = estimate_tokens(&question_chunk_prompt(&question, &earlier, is_pl, 1, 99)) + estimate_tokens(chunk);
                        let last = estimate_tokens(system_prompt_for_mode("question", lang)) + estimate_tokens(&with_question(chunk, &question, &earlier, is_pl));
                        assert!(ctx_for(part.max(last), OUTPUT_RESERVE_TOKENS) <= ctx, "{lang}, {} znaków", text.len());
                    }
                }
            }
        }
    }

    #[test]
    fn context_covers_every_mode() {
        let chunk = "ż".repeat(CHUNK_TOKENS * CHARS_PER_TOKEN);
        for mode in ["summary", "action_items", "cleanup"] {
            for lang in ["pl", "en"] {
                let prompt = estimate_tokens(system_prompt_for_mode(mode, lang)).max(estimate_tokens(&chunk_prompt(mode, lang == "pl", 1, 99)));
                let ctx = run_ctx(mode, &[chunk.clone(), "koniec".into()], false);
                assert!(ctx >= ctx_for(prompt + estimate_tokens(&chunk), output_reserve(mode, &chunk)), "{mode} {lang}");
                assert!(ctx <= SIDECAR_CTX_TOKENS);
            }
        }
    }

    #[test]
    fn long_text_splits_without_losing_words() {
        let sentence = "To jest zdanie testowe o kocie w butach. ";
        let text = sentence.repeat(2000);
        let chunks = split_into_chunks(&text, 10_000);
        assert!(chunks.len() > 1);
        assert!(chunks.iter().all(|c| c.chars().count() <= 10_000));
        let rejoined: Vec<&str> = chunks.iter().flat_map(|c| c.split_whitespace()).collect();
        let original: Vec<&str> = text.split_whitespace().collect();
        assert_eq!(rejoined, original);
        // Cięcia na granicach zdań.
        assert!(chunks[..chunks.len() - 1].iter().all(|c| c.ends_with('.')));
    }

    #[test]
    fn ctx_fits_prompt_and_is_bounded() {
        assert_eq!(ctx_for(100, OUTPUT_RESERVE_TOKENS), 4096);
        assert!(ctx_for(5_200, OUTPUT_RESERVE_TOKENS) >= 5_200 + OUTPUT_RESERVE_TOKENS);
        assert_eq!(ctx_for(1_000_000, OUTPUT_RESERVE_TOKENS), MAX_CTX_TOKENS);
        // Jedna pełna część mieści się w kontekście sidecara.
        assert!(ctx_for(CHUNK_TOKENS + 300, OUTPUT_RESERVE_TOKENS) <= SIDECAR_CTX_TOKENS);
    }

    #[test]
    fn cleanup_reserves_room_for_full_rewrite() {
        let chunk = "słowo ".repeat(CHUNK_TOKENS * CHARS_PER_TOKEN / 6);
        let input = estimate_tokens(&chunk);
        let reserve = output_reserve("cleanup", &chunk);
        assert!(reserve >= input, "redakcja musi zmieścić przepisany fragment");
        assert_eq!(output_reserve("summary", &chunk), OUTPUT_RESERVE_TOKENS);
        // Pełna część + jej przepisanie mieści się w Ollamie i w sidecarze.
        let system = estimate_tokens(system_prompt_for_mode("cleanup", "pl"));
        let ctx = ctx_for(system + input, reserve);
        assert!(ctx >= system + input + reserve);
        assert!(ctx <= SIDECAR_CTX_TOKENS && ctx <= MAX_CTX_TOKENS);
    }

    #[test]
    fn cleanup_warns_when_the_length_changed_a_lot() {
        let src = "to jest zdanie testowe ".repeat(100);
        // Interpunkcja, akapity i usunięte pojedyncze słowa nie są skróceniem.
        assert_eq!(cleanup_percent(&[(&src, &src.replace("testowe ", "testowe.\n\n"))]), None);
        assert_eq!(cleanup_percent(&[(&src, &src.replace("to ", ""))]), None);
        assert_eq!(cleanup_percent(&[(&src, "to jest zdanie")]), Some(0));
        assert_eq!(cleanup_percent(&[("", "")]), None);
        // Jedna streszczona część z pięciu: średnia 85%, ale ostrzeżenie musi być.
        let short: String = src.chars().take(src.chars().count() / 4).collect();
        let p = [(&*src, &*src), (&*src, &*src), (&*src, &*short), (&*src, &*src), (&*src, &*src)];
        assert!(cleanup_percent(&p).is_some_and(|n| (80..=90).contains(&n)));
        let long = src.repeat(3);
        assert_eq!(cleanup_percent(&[(&src, &short), (&src, &long)]), Some(99), "utrata treści ma pierwszeństwo");
        // Dopisana treść: prawdziwe wyniki 157% i 399%; zwykłe 107% bez ostrzeżenia.
        assert_eq!(cleanup_percent(&[(&src, &src.repeat(4))]), Some(400));
        assert_eq!(cleanup_percent(&[(&src, &format!("{src}{}", &src[..src.len() / 14]))]), None);
        let p = [(&*src, &*src), (&*src, &*src), (&*src, &*src), (&*src, &*src), (&*src, &*src), (&*src, &*src), (&*src, &*long)];
        assert_eq!(cleanup_percent(&p), Some(128), "jedna wydłużona część w długim tekście");
    }

    #[test]
    fn parses_ollama_and_openai_lines() {
        let l = r#"{"message":{"role":"assistant","content":"Kot"},"done":false}"#;
        assert_eq!(parse_ollama_line(l).unwrap().as_deref(), Some("Kot"));
        assert!(parse_ollama_line(r#"{"error":"model not found"}"#).is_err());
        assert!(matches!(parse_openai_sse_line("data: [DONE]"), SseLine::Done));
        let d = r#"data: {"choices":[{"delta":{"content":"ż"}}]}"#;
        assert!(matches!(parse_openai_sse_line(d), SseLine::Delta(s) if s == "ż"));
    }
}
