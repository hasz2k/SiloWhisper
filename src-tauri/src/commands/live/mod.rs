//! Napisy na żywo (wersja testowa): w trakcie nagrywania osobny wątek doczytuje nowe próbki z pliku
//! nagrania, tnie je po pauzach i przepisuje Whisperem. Samo nagrywanie i pełna transkrypcja po Stop
//! działają bez zmian; ten tekst to tylko podgląd.
pub mod chunker;
pub mod translate;
pub mod wav_tail;

use crate::commands::capture::{self, CaptureState};
use crate::commands::devices;
use crate::commands::model::{models_dir, AVAILABLE_MODELS};
use crate::commands::transcribe::{abort_callback_trampoline, build_initial_prompt, num_cpus, resolve_whisper_model};
use crate::commands::vad;
use anyhow::{anyhow, Result};
use chunker::{choose_cut, strip_repeat, Cut, LangTracker};
use serde::Serialize;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use wav_tail::WavTail;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext};

const RATE: usize = 16_000;
/// Co ile sprawdzamy, czy w pliku przybyło dźwięku.
const POLL: Duration = Duration::from_millis(500);
/// Gdy jedno źródło nagrania mieszanego wyprzedza drugie o tyle, drugie uznajemy za ciche i dopełniamy zerami
/// (ScreenCaptureKit może nie wysyłać nic, gdy system milczy).
const MAX_SKEW: usize = 2 * RATE;
/// Ile końcowych znaków poprzedniego tekstu idzie do Whispera jako podpowiedź ciągłości.
const PROMPT_TAIL_CHARS: usize = 200;

/// Plik logu napisów na żywo (wersja testowa): dopisywany przy każdym uruchomieniu, niezależnie od tego,
/// jak program wystartował. Na macOS: ~/Library/Logs/<identyfikator>/live.log.
static LOG_FILE: Mutex<Option<std::fs::File>> = Mutex::new(None);

/// Czy log zawiera treść wypowiedzi. Tylko w becie: w zwykłym wydaniu zapis rozmów nie może po cichu zostawać na dysku.
static LOG_TEXT: AtomicBool = AtomicBool::new(false);

/// Tekst do logu: cały w becie, w zwykłym wydaniu sama długość.
fn for_log(text: &str) -> String {
    if LOG_TEXT.load(Ordering::Relaxed) {
        format!("{text:?}")
    } else {
        format!("({} znaków)", text.chars().count())
    }
}

/// Wpis spoza napisów (np. czas transkrypcji pliku) w tym samym logu.
pub(crate) fn log_event(app: &AppHandle, line: &str) {
    if LOG_FILE.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
        open_log(app);
    }
    log_line(line);
}

fn log_line(line: &str) {
    eprintln!("[live] {line}");
    if let Some(f) = LOG_FILE.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        use std::io::Write;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let _ = writeln!(f, "{now} {line}");
    }
}

fn open_log(app: &AppHandle) {
    let Ok(dir) = app.path().app_log_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let file = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("live.log")).ok();
    *LOG_FILE.lock().unwrap_or_else(|e| e.into_inner()) = file;
    let beta = app.config().identifier.ends_with(".beta");
    LOG_TEXT.store(beta || cfg!(debug_assertions), Ordering::Relaxed);
    log_line(&format!("program {}, {}", app.package_info().version, crate::commands::diagnostics::machine()));
}

/// Jeden przepisany kawałek, wysyłany do interfejsu jako zdarzenie `live-caption`.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Caption {
    /// Kolejny numer kawałka w sesji (tłumaczenie odnosi się do niego).
    pub id: u64,
    /// Kod języka tekstu: ustawiony w programie albo rozpoznany przez Whispera.
    pub lang: String,
    pub text: String,
    /// Długość dźwięku w kawałku.
    pub audio_ms: u64,
    /// Ile trwało przepisanie kawałka.
    pub process_ms: u64,
}

/// Trwająca sesja: flaga stopu (nowa przy każdym starcie) i wątki (napisy, ewentualnie tłumacz).
struct Session {
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

#[derive(Default)]
pub struct LiveState {
    session: Mutex<Option<Session>>,
}

/// Skleja nowe próbki ze źródeł w jeden strumień (suma, przycięta do −1…1). Zabiera tyle, ile mają
/// wszystkie źródła, chyba że któreś wyprzedza inne o więcej niż `MAX_SKEW`.
fn mix_ready(pending: &mut [Vec<f32>]) -> Vec<f32> {
    let longest = pending.iter().map(Vec::len).max().unwrap_or(0);
    let shortest = pending.iter().map(Vec::len).min().unwrap_or(0);
    let n = if longest - shortest > MAX_SKEW { longest } else { shortest };
    let mut out = vec![0.0f32; n];
    for p in pending.iter_mut() {
        let take = n.min(p.len());
        for (o, s) in out.iter_mut().zip(p.drain(..take)) {
            *o += s;
        }
    }
    for o in out.iter_mut() {
        *o = o.clamp(-1.0, 1.0);
    }
    out
}

/// Zaległość, powyżej której najstarszy dźwięk jest pomijany (sprzęt nie nadąża).
const MAX_BACKLOG: usize = 30 * RATE;

/// Przycina bufor do `MAX_BACKLOG` od końca; zwraca liczbę pominiętych próbek.
fn trim_backlog(buf: &mut Vec<f32>) -> usize {
    let excess = buf.len().saturating_sub(MAX_BACKLOG);
    buf.drain(..excess);
    excess
}

/// Końcówka tekstu (pełne słowa, najwyżej `PROMPT_TAIL_CHARS` znaków).
fn tail_chars(text: &str) -> &str {
    let count = text.chars().count();
    if count <= PROMPT_TAIL_CHARS {
        return text;
    }
    let start = text.char_indices().nth(count - PROMPT_TAIL_CHARS).map_or(0, |(i, _)| i);
    let rest = &text[start..];
    rest.find(' ').map_or(rest, |i| &rest[i + 1..])
}

/// Czy cały tekst to dopiski w nawiasach albo gwiazdkach, np. „[MUZYKA]” lub „[Dzień dobry] (śmiech)”.
fn only_bracketed(text: &str) -> bool {
    let mut closing: Option<char> = None;
    let mut any = false;
    for c in text.chars() {
        match closing {
            Some(end) if c == end => closing = None,
            Some(_) => {}
            None => {
                closing = match c {
                    '[' => Some(']'),
                    '(' => Some(')'),
                    '*' => Some('*'),
                    '♪' => Some('♪'),
                    _ if c.is_whitespace() || matches!(c, '.' | ',' | '-' | '…') => continue,
                    _ => return false,
                };
                any = true;
            }
        }
    }
    any && closing.is_none()
}

/// Pomiar 2026-12-24 (medium): dopiski zmyślone w muzyce i szumie mają pewność 0,57–0,80 i „brak mowy”
/// 0,57–0,96; zwykła mowa odpowiednio od 0,83 i do 0,49.
const UNSURE_BELOW: f32 = 0.7;
const NO_SPEECH_FROM: f32 = 0.5;

/// Napis do ukrycia: same dopiski w nawiasach ORAZ Whisper nie jest ich pewien. Zwykły tekst zostaje zawsze.
fn is_unsure_note(text: &str, sure: Option<f32>, no_speech: f32) -> bool {
    only_bracketed(text) && (sure.is_none_or(|p| p < UNSURE_BELOW) || no_speech >= NO_SPEECH_FROM)
}

/// Średnia pewność Whispera (0–1) dla słów kawałka, bez znaczników specjalnych; `None` bez słów.
fn confidence(state: &whisper_rs::WhisperState, eot: i32) -> Option<f32> {
    let mut p = Vec::new();
    for seg in state.as_iter() {
        for token in (0..seg.n_tokens()).filter_map(|i| seg.get_token(i)) {
            if token.token_id() < eot {
                p.push(token.token_probability());
            }
        }
    }
    (!p.is_empty()).then(|| p.iter().sum::<f32>() / p.len() as f32)
}

/// Główna pętla. `drain_on_stop`: po ustawieniu stopu przepisz jeszcze resztę bufora (testy);
/// w programie false, żeby Stop nie czekał na Whispera. `still_recording`: false kończy pętlę
/// (nagranie zatrzymane inną drogą albo zaczęło się nowe), żeby wątek nie trzymał modelu.
#[allow(clippy::too_many_arguments)]
fn run_loop(
    mut sources: Vec<WavTail>,
    whisper: &WhisperContext,
    vad_model: &Path,
    language: &str,
    vocabulary: Option<&str>,
    stop: &AtomicBool,
    drain_on_stop: bool,
    still_recording: &dyn Fn() -> bool,
    mut emit: impl FnMut(Caption),
) -> Result<()> {
    let mut state = whisper.create_state().map_err(|e| anyhow!("Nie można utworzyć stanu Whispera: {e}"))?;
    let mut pending: Vec<Vec<f32>> = vec![Vec::new(); sources.len()];
    let mut buf: Vec<f32> = Vec::new();
    let mut previous = String::new();
    // Próbki pominięte, bo sprzęt nie nadążał; sygnalizowane „…” przed następnym tekstem.
    let mut skipped = 0usize;
    let mut next_id = 0u64;
    let mut tracker = LangTracker::default();

    loop {
        let stopping = stop.load(Ordering::Relaxed);
        if (stopping && !drain_on_stop) || !still_recording() {
            return Ok(());
        }
        for (src, p) in sources.iter_mut().zip(pending.iter_mut()) {
            p.extend(src.read_new()?);
        }
        if stopping {
            // Koniec: wszystko, co zostało, bez czekania na drugie źródło.
            let longest = pending.iter().map(Vec::len).max().unwrap_or(0);
            for p in pending.iter_mut() {
                p.resize(longest, 0.0);
            }
        }
        buf.extend(mix_ready(&mut pending));
        skipped += trim_backlog(&mut buf);

        while !buf.is_empty() {
            if buf.len() < chunker::MIN_LEN && !stopping {
                break;
            }
            // Kawałek nigdy nie przekracza MAX_LEN, więc VAD wystarczy na początku bufora
            // (po zaległościach bufor bywa długi, a VAD na całości kosztowałby za dużo).
            let window = buf.len().min(chunker::MAX_LEN + chunker::PAUSE);
            let speech = vad::detect_speech(vad_model, &buf[..window])?;
            let mut cut = choose_cut(window, &speech);
            if stopping && cut == Cut::Wait {
                // Ostatni kawałek przy zakończeniu (tylko w trybie `drain_on_stop`).
                cut = if speech.is_empty() { Cut::Drop(window) } else { Cut::Emit(window) };
            }
            match cut {
                Cut::Wait => break,
                Cut::Drop(n) => {
                    buf.drain(..n.min(buf.len()));
                    if !stopping {
                        break;
                    }
                }
                Cut::Emit(n) => {
                    let n = n.clamp(1, buf.len());
                    let started = Instant::now();
                    let prompt = [vocabulary.and_then(build_initial_prompt).unwrap_or_default(), tail_chars(&previous).to_string()]
                        .join(" ")
                        .trim()
                        .to_string();
                    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
                    // Język podany z góry albo już ustalony; puste: Whisper rozpoznaje sam (wolniej).
                    let forced = if language.is_empty() { tracker.next().unwrap_or_default() } else { language.to_string() };
                    params.set_language(Some(forced.as_str()).filter(|l| !l.is_empty()));
                    params.set_n_threads(num_cpus());
                    params.set_translate(false);
                    params.set_no_context(true);
                    params.set_no_timestamps(true);
                    params.set_suppress_blank(true);
                    params.set_print_special(false);
                    params.set_print_progress(false);
                    params.set_print_realtime(false);
                    params.set_print_timestamps(false);
                    if !prompt.is_empty() {
                        params.set_initial_prompt(&prompt);
                    }
                    // Stop przerywa Whispera w trakcie kawałka (poza `drain_on_stop`, gdzie stop jest
                    // ustawiony od początku). Flaga żyje dłużej niż wywołanie.
                    if !drain_on_stop {
                        unsafe {
                            params.set_abort_callback(Some(abort_callback_trampoline));
                            params.set_abort_callback_user_data(stop as *const AtomicBool as *mut c_void);
                        }
                    }
                    let result = state.full(params, &buf[..n]);
                    buf.drain(..n);
                    if stop.load(Ordering::Relaxed) && !drain_on_stop {
                        return Ok(());
                    }
                    result.map_err(|e| anyhow!("Błąd transkrypcji na żywo: {e}"))?;
                    let raw: String = state
                        .as_iter()
                        .filter_map(|seg| seg.to_str().ok().map(|t| t.trim().to_string()))
                        .filter(|t| !t.is_empty())
                        .collect::<Vec<_>>()
                        .join(" ");
                    let sure = confidence(&state, whisper.token_eot());
                    let no_speech = state.as_iter().map(|seg| seg.no_speech_probability()).fold(0.0, f32::max);
                    log_line(&format!(
                        "kawałek {} ms, Whisper {} ms, język „{}”, pewność {:.2}, brak mowy {no_speech:.2}, tekst: {}",
                        n * 1000 / RATE,
                        started.elapsed().as_millis(),
                        if forced.is_empty() { "auto" } else { &forced },
                        sure.unwrap_or(0.0),
                        for_log(&raw)
                    ));
                    if is_unsure_note(&raw, sure, no_speech) {
                        log_line("pominięty niepewny dopisek w nawiasach");
                        continue;
                    }
                    let mut text = strip_repeat(&previous, &raw);
                    if !text.is_empty() && skipped > 0 {
                        text = format!("… {text}");
                        skipped = 0;
                    }
                    let lang = if forced.is_empty() {
                        whisper_rs::get_lang_str(state.full_lang_id_from_state()).unwrap_or("").to_string()
                    } else {
                        forced.clone()
                    };
                    // Przy automatycznym języku: kawałek w obcym, pojedynczym języku to zwykle muzyka albo szum.
                    if !text.is_empty() && forced.is_empty() && !tracker.detected(&lang, sure) {
                        log_line(&format!("pominięty kawałek w języku „{lang}” (inny niż reszta nagrania albo niepewny)"));
                        continue;
                    }
                    if !text.is_empty() {
                        // Dopisek w podpowiedzi sprawiał, że Whisper powtarzał go w następnych kawałkach.
                        if !only_bracketed(&raw) {
                            previous = format!("{previous} {text}");
                        }
                        next_id += 1;
                        emit(Caption {
                            id: next_id,
                            lang,
                            text,
                            audio_ms: (n * 1000 / RATE) as u64,
                            process_ms: started.elapsed().as_millis() as u64,
                        });
                    }
                }
            }
        }
        if stopping {
            return Ok(());
        }
        std::thread::sleep(POLL);
    }
}

/// Pamięć modelu Whisper w trakcie pracy; dla pliku spoza listy jego rozmiar.
fn whisper_memory_gb(model: &std::path::Path) -> f32 {
    let known = AVAILABLE_MODELS.iter().find(|m| model.file_name().is_some_and(|n| n == m.filename));
    known.map_or_else(
        || std::fs::metadata(model).map_or(0.0, |m| m.len() as f32 / (1024.0 * 1024.0 * 1024.0)),
        |m| m.memory_gb(),
    )
}

/// Startuje napisy na żywo dla trwającego nagrania (wołane zaraz po `start_system_capture`).
#[tauri::command]
pub async fn start_live(
    app: AppHandle,
    model_id: Option<String>,
    vocabulary: Option<String>,
    translate_to: Option<String>,
    llm_id: Option<String>,
    device: Option<String>,
    llm_device: Option<String>,
    capture_state: State<'_, CaptureState>,
    live_state: State<'_, LiveState>,
) -> Result<(), String> {
    open_log(&app);
    let name = |d: &Option<String>| d.clone().filter(|d| !d.is_empty()).unwrap_or_else(|| "automatycznie".into());
    log_line(&format!("start_live: model {:?}, tłumaczenie {:?}, urządzenie {}, urządzenie AI {}", model_id, translate_to, name(&device), name(&llm_device)));
    // Whisper zawsze sam rozpoznaje język: z narzuconym innym językiem nie przepisuje, tylko nieudolnie tłumaczy.
    let translate_to = translate_to.filter(|t| translate::lang_name(t).is_some());
    let language = String::new();
    // Blokada przez cały start: równoległy start albo Stop poczeka, aż sesja zostanie zapisana.
    let mut session = live_state.session.lock().unwrap_or_else(|e| e.into_inner());
    finish(session.take());
    let files = capture::live_files(&capture_state);
    if files.is_empty() {
        log_line("błąd: brak trwającego nagrania");
        return Err("Napisy na żywo działają tylko w trakcie nagrywania".to_string());
    }
    let models = models_dir(&app).map_err(|e| e.to_string())?;
    let model = resolve_whisper_model(&models, model_id.as_deref())
        .ok_or_else(|| "Brak modelu Whisper do napisów na żywo. Pobierz model w menedżerze modeli.".to_string())?;
    let vad_model: PathBuf = app
        .path()
        .resource_dir()
        .map(|d| d.join(vad::MODEL_FILE))
        .ok()
        .filter(|p| p.exists())
        .ok_or_else(|| "Brak modelu wykrywania mowy (VAD)".to_string())?;

    log_line(&format!("start: model {}, język „{}”, pliki {:?}", model.display(), language, files));
    let stop = Arc::new(AtomicBool::new(false));
    let mut threads = Vec::new();
    // Whisper działa obok modelu tłumaczącego, więc liczy się do pamięci.
    let whisper_gb = whisper_memory_gb(&model);
    let translator_tx = translate_to.map(|target| {
        let (tx, rx) = std::sync::mpsc::channel::<translate::Piece>();
        let (app, stop) = (app.clone(), Arc::clone(&stop));
        threads.push(std::thread::spawn(move || translate::run(app, llm_id, llm_device, whisper_gb, target, rx, stop)));
        tx
    });
    let flag = Arc::clone(&stop);
    let handle = std::thread::spawn(move || {
        let run = || -> Result<()> {
            let path = model.to_str().ok_or_else(|| anyhow!("Nieprawidłowa ścieżka modelu"))?;
            let started = Instant::now();
            let ctx = WhisperContext::new_with_params(path, devices::whisper_params(device.as_deref()))
                .map_err(|e| anyhow!("Nie można wczytać modelu: {e}"))?;
            log_line(&format!("model Whisper wczytany w {} ms", started.elapsed().as_millis()));
            // Wczytywania modelu nie da się przerwać: Stop w tym czasie sprawdzamy dopiero tutaj.
            if flag.load(Ordering::Relaxed) {
                return Ok(());
            }
            let sources = files.iter().cloned().map(WavTail::new).collect();
            let still_recording = || capture::live_files(&app.state::<CaptureState>()) == files;
            run_loop(sources, &ctx, &vad_model, &language, vocabulary.as_deref(), &flag, false, &still_recording, |c| {
                if let Some(tx) = &translator_tx {
                    let _ = tx.send(translate::Piece { id: c.id, text: c.text.clone(), lang: c.lang.clone() });
                }
                let _ = app.emit("live-caption", c);
            })
        };
        let result = run();
        log_line(&format!("koniec: {:?}", result.as_ref().map(|_| "ok")));
        if let Err(e) = result {
            let _ = app.emit("live-error", e.to_string());
        }
    });
    threads.push(handle);
    *session = Some(Session { stop, threads });
    Ok(())
}

/// Kończy napisy na żywo i czeka (najwyżej `STOP_WAIT`), aż wątek zwolni model. Bez sesji nic nie robi.
#[tauri::command]
pub async fn stop_live(live_state: State<'_, LiveState>) -> Result<(), String> {
    stop_session(&live_state);
    Ok(())
}

/// Kończy napisy na żywo (wołane też przez `stop_system_capture`). Blokada tylko na czas `take`.
pub fn stop_session(live_state: &LiveState) {
    let session = live_state.session.lock().unwrap_or_else(|e| e.into_inner()).take();
    finish(session);
}

/// Najdłuższe czekanie na wątki po Stop. Whisper nie przerywa rozpoczętego kodowania kawałka, a na procesorze
/// trwa ono kilka sekund; wątek z ustawioną flagą kończy się potem sam i zwalnia model.
const STOP_WAIT: Duration = Duration::from_secs(2);

fn finish(session: Option<Session>) {
    if let Some(Session { stop, threads }) = session {
        stop.store(true, Ordering::Relaxed);
        let deadline = Instant::now() + STOP_WAIT;
        while threads.iter().any(|t| !t.is_finished()) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_does_not_wait_for_a_slow_chunk() {
        let stop = Arc::new(AtomicBool::new(false));
        let slow = std::thread::spawn(|| std::thread::sleep(Duration::from_secs(6)));
        let started = Instant::now();
        finish(Some(Session { stop: Arc::clone(&stop), threads: vec![slow] }));
        assert!(stop.load(Ordering::Relaxed));
        assert!(started.elapsed() < Duration::from_secs(4));
        // Szybki wątek: bez zbędnego czekania.
        let quick = std::thread::spawn(|| {});
        let started = Instant::now();
        finish(Some(Session { stop, threads: vec![quick] }));
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn mix_takes_common_length() {
        let mut p = vec![vec![0.5; 100], vec![0.25; 60]];
        let out = mix_ready(&mut p);
        assert_eq!(out.len(), 60);
        assert!((out[0] - 0.75).abs() < 1e-6);
        assert_eq!(p[0].len(), 40);
        assert!(p[1].is_empty());
    }

    #[test]
    fn mix_pads_silent_source_after_skew() {
        let mut p = vec![vec![0.5; MAX_SKEW + 10], vec![]];
        let out = mix_ready(&mut p);
        assert_eq!(out.len(), MAX_SKEW + 10);
        assert!(p[0].is_empty());
    }

    #[test]
    fn backlog_keeps_newest_30_s() {
        let mut buf: Vec<f32> = (0..40 * RATE).map(|i| i as f32).collect();
        assert_eq!(trim_backlog(&mut buf), 10 * RATE);
        assert_eq!(buf.len(), MAX_BACKLOG);
        assert_eq!(buf[0], (10 * RATE) as f32);
        let mut short = vec![0.0f32; 20 * RATE];
        assert_eq!(trim_backlog(&mut short), 0);
        assert_eq!(short.len(), 20 * RATE);
    }

    #[test]
    fn hides_only_unsure_bracketed_notes() {
        for t in ["[Dzień dobry]", " (upbeat music) ", "[MUZYKA] (śmiech)", "*śpiew*", "♪ la la ♪", "[Muzyka]."] {
            assert!(only_bracketed(t), "{t}");
        }
        for t in ["", "...", "Dzień dobry", "[śmiech] No dobrze", "Tak (chyba)", "[urwane", "- Tak"] {
            assert!(!only_bracketed(t), "{t}");
        }
        assert!(is_unsure_note("[Dzień dobry]", Some(0.57), 0.0));
        assert!(is_unsure_note("(upbeat music)", Some(0.8), 0.9));
        assert!(is_unsure_note("[MUZYKA]", None, 0.0));
        // Pewny dopisek i niepewna zwykła mowa zostają.
        assert!(!is_unsure_note("[śmiech]", Some(0.9), 0.1));
        assert!(!is_unsure_note("Dzień dobry", Some(0.2), 0.9));
    }

    #[test]
    fn tail_chars_cuts_at_word() {
        let text = "słowo ".repeat(100);
        let tail = tail_chars(&text);
        assert!(tail.chars().count() <= PROMPT_TAIL_CHARS);
        assert!(tail.starts_with("słowo"));
        assert_eq!(tail_chars("krótki"), "krótki");
    }

    /// Plik nagrywany w tej chwili przez inny program (np. pw-record): napisy przez LIVE_TEST_SECS sekund.
    /// Uruchom: AI_TRANSKRYPT_TEST_MODEL=... LIVE_TEST_WAV=/tmp/x.wav LIVE_TEST_SECS=40 cargo test live_from_growing_file -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_from_growing_file() {
        let model = std::env::var("AI_TRANSKRYPT_TEST_MODEL").expect("AI_TRANSKRYPT_TEST_MODEL");
        let wav = std::env::var("LIVE_TEST_WAV").expect("LIVE_TEST_WAV");
        let secs: u64 = std::env::var("LIVE_TEST_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(30);
        let lang = std::env::var("AI_TRANSKRYPT_TEST_LANG").unwrap_or_else(|_| "pl".into());
        let vad_model = Path::new(env!("CARGO_MANIFEST_DIR")).join(vad::MODEL_FILE);
        let ctx = WhisperContext::new_with_params(&model, devices::whisper_params(std::env::var("LIVE_TEST_DEVICE").ok().as_deref())).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let timer = Arc::clone(&stop);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(secs));
            timer.store(true, Ordering::Relaxed);
        });
        let started = Instant::now();
        let mut count = 0;
        run_loop(vec![WavTail::new(PathBuf::from(wav))], &ctx, &vad_model, &lang, None, &stop, false, &|| true, |c| {
            count += 1;
            println!("[t={:.1}s] [{} ms / {} ms] {}", started.elapsed().as_secs_f32(), c.audio_ms, c.process_ms, c.text);
        })
        .unwrap();
        let stop_delay = started.elapsed().as_secs_f32() - secs as f32;
        println!("stop po {stop_delay:.2} s, kawałków {count}");
        assert!(count > 0);
        assert!(stop_delay < 2.0, "Stop czekał za długo: {stop_delay} s");
    }

    /// Prawdziwy model na pliku z nagraniem.
    /// Uruchom: AI_TRANSKRYPT_TEST_MODEL=.../ggml-small.bin cargo test run_on_file_produces_text -- --ignored --nocapture
    #[test]
    #[ignore]
    fn run_on_file_produces_text() {
        let model = std::env::var("AI_TRANSKRYPT_TEST_MODEL").expect("AI_TRANSKRYPT_TEST_MODEL");
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let wav = std::env::var("LIVE_TEST_WAV")
            .map_or_else(|_| root.join("08-KKBaczynski-Dziecko-czyta-Adrian-Wisniewski-16k.wav"), PathBuf::from);
        let lang = std::env::var("AI_TRANSKRYPT_TEST_LANG").unwrap_or_else(|_| "pl".into());
        let vad_model = Path::new(env!("CARGO_MANIFEST_DIR")).join(vad::MODEL_FILE);
        let ctx = WhisperContext::new_with_params(&model, devices::whisper_params(std::env::var("LIVE_TEST_DEVICE").ok().as_deref())).unwrap();
        let stop = AtomicBool::new(true);
        LOG_TEXT.store(true, Ordering::Relaxed);
        let mut captions = Vec::new();
        run_loop(vec![WavTail::new(wav)], &ctx, &vad_model, &lang, None, &stop, true, &|| true, |c| {
            println!("[{} ms / {} ms] {}", c.audio_ms, c.process_ms, c.text);
            captions.push(c);
        })
        .unwrap();
        let text: String = captions.iter().map(|c| c.text.as_str()).collect::<Vec<_>>().join(" ");
        assert!(text.chars().count() > 50, "za mało tekstu: {text}");
    }
}
