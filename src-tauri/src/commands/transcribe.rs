use crate::audio::decode::decode_to_16k_mono;
use crate::commands::apple_speech::{self, Engine};
use crate::commands::{capture_mix, devices, diarize, license, parakeet};
use crate::commands::usage::{grant, remaining_in, Feature, Usage, FREE_LIMITS_ENABLED};
use crate::commands::vad::{self, Span};
use crate::commands::model::{find_model_spec, is_model_file_valid, models_dir, AVAILABLE_MODELS};
use crate::AppState;
use anyhow::{anyhow, Result};
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperState};

#[derive(Clone, serde::Serialize)]
pub struct ProgressPayload {
    pub percent: u8,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TranscriptWord {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    /// Średnie prawdopodobieństwo tokenów słowa (0–1).
    pub p: f32,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct TranscriptSegment {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    /// Słowa ze znacznikami czasu. Puste, gdy whisper ich nie podał.
    #[serde(default)]
    pub words: Vec<TranscriptWord>,
    /// Numer mówcy z diaryzacji (0, 1, 2…); brak, gdy diaryzacji nie było.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker: Option<u32>,
    /// Ścieżka nagrania mieszanego, z której pochodzi segment; brak przy zwykłych plikach.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track: Option<Track>,
}

/// Ścieżka nagrania „mikrofon + dźwięk systemowy”.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Track {
    Mic,
    System,
}

/// Dźwięk do transkrypcji: cały plik (`track: None`) albo jedna ścieżka nagrania mieszanego.
struct Input {
    track: Option<Track>,
    audio: Vec<f32>,
    /// Fragmenty po wycięciu ciszy (puste: dźwięk bez zmian).
    spans: Vec<Span>,
}

/// Token tekstowy whispera: surowe bajty, czasy w milisekundach, prawdopodobieństwo.
pub(crate) struct RawToken<'a> {
    pub bytes: &'a [u8],
    pub start_ms: u64,
    pub end_ms: u64,
    pub p: f32,
}

/// Składa tokeny w słowa. Nowe słowo zaczyna token z wiodącą spacją.
/// Bajty łączymy przed dekodowaniem UTF-8, bo whisper potrafi podzielić
/// jedną literę (np. „ą”) na dwa tokeny. Czasy są przycinane do segmentu
/// i nie cofają się.
pub(crate) fn group_words(tokens: &[RawToken], seg_start: u64, seg_end: u64) -> Vec<TranscriptWord> {
    struct Acc {
        bytes: Vec<u8>,
        start: u64,
        end: u64,
        p_sum: f32,
        n: u32,
    }
    let mut accs: Vec<Acc> = Vec::new();
    for t in tokens {
        if t.bytes.is_empty() {
            continue;
        }
        let starts_word = t.bytes[0] == b' ' || accs.is_empty();
        if starts_word {
            accs.push(Acc { bytes: Vec::new(), start: t.start_ms, end: t.end_ms, p_sum: 0.0, n: 0 });
        }
        let a = accs.last_mut().unwrap();
        a.bytes.extend_from_slice(t.bytes);
        a.end = a.end.max(t.end_ms);
        a.p_sum += t.p;
        a.n += 1;
    }

    let seg_end = seg_end.max(seg_start);
    let mut words = Vec::with_capacity(accs.len());
    let mut last_start = seg_start;
    for a in accs {
        let text = String::from_utf8_lossy(&a.bytes).trim().to_string();
        if text.is_empty() {
            continue;
        }
        let start = a.start.clamp(last_start, seg_end);
        let end = a.end.clamp(start, seg_end);
        last_start = start;
        words.push(TranscriptWord { start_ms: start, end_ms: end, text, p: a.p_sum / a.n as f32 });
    }
    words
}

#[derive(Clone, serde::Serialize)]
pub struct TranscriptionResult {
    pub text: String,
    pub segments: Vec<TranscriptSegment>,
    /// Wersja darmowa: mówcy rozpoznani tylko do tej chwili (ms); brak = całe nagranie albo bez diaryzacji.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speakers_limit_ms: Option<u64>,
    /// Język nagrania: wybrany przez użytkownika albo wykryty przez Whispera; brak = nieznany.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
}

// Funkcja trampoliny – wywoływana przez Whisper w trakcie obliczeń
pub(crate) extern "C" fn abort_callback_trampoline(user_data: *mut c_void) -> bool {
    if user_data.is_null() {
        return false;
    }
    let flag = unsafe { &*(user_data as *const AtomicBool) };
    flag.load(Ordering::Relaxed)
}

#[tauri::command]
pub fn cancel_transcription(state: tauri::State<AppState>) {
    state.cancel_flag.store(true, Ordering::Relaxed);
}

/// Najdłuższa podpowiedź dla Whispera (w znakach). Whisper bierze do ~224 tokenów,
/// a polskie litery zajmują po kilka tokenów, więc limit jest ostrożny.
const MAX_PROMPT_CHARS: usize = 400;

/// Zamienia słownik użytkownika (przecinki, średniki lub osobne linie) na podpowiedź
/// dla Whispera: "Kowalski, SiloWhisper, Bielik." Usuwa puste pozycje, powtórzenia
/// (bez względu na wielkość liter) i znaki NUL (whisper-rs na nich panikuje).
/// Dodaje całe pozycje, dopóki mieszczą się w limicie.
pub fn build_initial_prompt(raw: &str) -> Option<String> {
    let mut seen = std::collections::HashSet::new();
    let items: Vec<String> = raw
        .split(|c| matches!(c, ',' | ';' | '\n' | '\r'))
        .map(|item| {
            item.split(|c: char| c.is_whitespace() || c == '\0')
                .filter(|w| !w.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|item| !item.is_empty() && seen.insert(item.to_lowercase()))
        .collect();

    let first = items.first()?;
    if first.chars().count() + 1 > MAX_PROMPT_CHARS {
        let cut: String = first.chars().take(MAX_PROMPT_CHARS - 1).collect();
        return Some(format!("{}.", cut.trim_end()));
    }

    let mut prompt = first.clone();
    let mut len = prompt.chars().count();
    for item in &items[1..] {
        let add = 2 + item.chars().count();
        if len + add + 1 > MAX_PROMPT_CHARS {
            break;
        }
        prompt.push_str(", ");
        prompt.push_str(item);
        len += add;
    }
    prompt.push('.');
    Some(prompt)
}

#[tauri::command]
pub async fn transcribe_file(
    app: AppHandle,
    path: String,
    language: String,
    model_id: Option<String>,
    vocabulary: Option<String>,
    vad: Option<bool>,
    diarize: Option<bool>,
    num_speakers: Option<u32>,
    engine: Option<String>,
    device: Option<String>,
) -> Result<TranscriptionResult, String> {
    let speakers = diarize.unwrap_or(false).then_some(num_speakers.filter(|n| *n > 0));
    // Silnik macOS tylko na wyraźny wybór użytkownika i tylko dla EN/DE; resztę robi Whisper.
    // Parakeet też tylko na wyraźny wybór; języki, których nie zna, przepisuje Whisper.
    let engine = if engine.as_deref() == Some("parakeet") && parakeet::supports(&language) {
        Engine::Parakeet
    } else {
        apple_speech::engine_for(cfg!(target_os = "macos"), engine.as_deref() == Some("apple"), &language, true)
    };
    transcribe_inner(app, path, language, model_id, vocabulary, vad.unwrap_or(true), speakers, engine, device)
    .await
    .map_err(|e| e.to_string())
}

/// Wybrany model Whisper, a gdy go nie ma albo jest uszkodzony: pierwszy poprawny z listy.
pub(crate) fn resolve_whisper_model(models_dir: &std::path::Path, model_id: Option<&str>) -> Option<PathBuf> {
    let requested_spec = model_id.and_then(find_model_spec).or_else(|| find_model_spec("small"))?;
    std::iter::once(requested_spec)
        .chain(AVAILABLE_MODELS.iter())
        .map(|spec| (models_dir.join(spec.filename), spec))
        .find(|(path, spec)| is_model_file_valid(path, spec))
        .map(|(path, _)| path)
}

async fn transcribe_inner(
    app: AppHandle,
    path: String,
    language: String,
    model_id: Option<String>,
    vocabulary: Option<String>,
    use_vad: bool,
    // Rozpoznawanie mówców: None = wyłączone, Some(None) = liczba automatycznie, Some(Some(n)) = n mówców.
    speakers: Option<Option<u32>>,
    engine: Engine,
    // Karta, procesor albo automatycznie (zob. `devices`).
    device: Option<String>,
) -> Result<TranscriptionResult> {
    let file_path = PathBuf::from(&path);
    if !file_path.exists() {
        return Err(anyhow!("Plik nie istnieje: {}", path));
    }

    // Reset flagi anulowania przed startem
    let cancel_flag = app.state::<AppState>().cancel_flag.clone();
    cancel_flag.store(false, Ordering::Relaxed);

    // Ścieżka do wybranego modelu w app_data_dir (z fallbackiem na pierwszy poprawny model)
    let models_dir = models_dir(&app)?;

    let model_path = resolve_whisper_model(&models_dir, model_id.as_deref());
    if engine == Engine::Parakeet && parakeet::model_paths(&models_dir).is_none() {
        return Err(anyhow!("Brak modelu Parakeet. Pobierz go w Ustawieniach."));
    }
    // Silnik macOS i Parakeet nie potrzebują modelu Whisper.
    if engine == Engine::Whisper && model_path.is_none() {
        return Err(anyhow!(
            "Brak poprawnego modelu Whisper w {}. Pobierz model ponownie w menedżerze modeli.",
            models_dir.display()
        ));
    }

    if speakers.is_some() && diarize::model_paths(&models_dir).is_none() {
        return Err(anyhow!("Brak modeli rozpoznawania mówców. Pobierz je w Ustawieniach."));
    }

    // Dekodowanie audio (blokujące – przenieś do spawn_blocking)
    // Nagranie mieszane ma obok osobne ścieżki mikrofonu i systemu: przepisujemy je osobno,
    // bo z miksu Whisper zapisuje tylko jeden z dwóch głosów naraz.
    let sources: Vec<(Option<Track>, Vec<f32>)> = tokio::task::spawn_blocking(move || {
        match capture_mix::read_tracks(&file_path) {
            Some((mic, system)) => Ok(vec![(Some(Track::Mic), mic), (Some(Track::System), system)]),
            None => decode_to_16k_mono(&file_path).map(|audio| vec![(None, audio)]),
        }
    })
    .await
    .map_err(|e| anyhow!("Błąd zadania dekodowania: {e}"))??;

    if sources.iter().all(|(_, audio)| audio.is_empty()) {
        return Err(anyhow!("Brak danych audio"));
    }

    // Jeśli użytkownik anulował już na etapie dekodowania
    if cancel_flag.load(Ordering::Relaxed) {
        return Err(anyhow!("Transkrypcja anulowana"));
    }

    // Diaryzacja idzie na całym nagraniu (czasy segmentów są już przeliczone na oryginał),
    // a w nagraniu mieszanym tylko na dźwięku systemowym: na mikrofonie mówi użytkownik.
    let mut original: Option<Vec<f32>> = None;

    // Wycinanie ciszy (Silero VAD): Whisper dostaje tylko mowę, czasy przeliczamy z powrotem.
    // Błąd VAD nie psuje transkrypcji: wtedy idzie całe nagranie.
    let vad_model = app.path().resource_dir().ok().map(|d| d.join(vad::MODEL_FILE)).filter(|p| p.exists());
    let mut inputs: Vec<Input> = Vec::new();
    for (track, audio) in sources {
        let keep = (speakers.is_some() && track != Some(Track::Mic)).then(|| audio.clone());
        let model = vad_model.clone();
        let input = tokio::task::spawn_blocking(move || prepare_input(track, audio, use_vad, model.as_deref()))
            .await
            .map_err(|e| anyhow!("Błąd zadania VAD: {e}"))?;
        if let Some(input) = input {
            original = original.or(keep);
            inputs.push(input);
        }
    }
    if inputs.is_empty() {
        return Err(anyhow!("Nie wykryto mowy w nagraniu. Wyłącz „Wycinaj ciszę”, jeśli to pomyłka."));
    }

    // Transkrypcja
    let audio_ms = inputs.iter().map(|i| i.audio.len()).sum::<usize>() / 16;
    let engine_name = match (&engine, &model_path) {
        (Engine::Whisper, Some(p)) => p.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
        (Engine::Parakeet, _) => "Parakeet v3".to_string(),
        _ => "silnik macOS".to_string(),
    };
    let device = if engine == Engine::Parakeet { Some("cpu".to_string()) } else { device };
    let device_name = device.clone().filter(|d| !d.is_empty()).unwrap_or_else(|| "auto".into());
    let started = std::time::Instant::now();
    let chosen = Some(language.clone()).filter(|l| !l.is_empty());
    let (parts, detected) = match engine {
        Engine::Apple => (run_apple(&app, &inputs, &language, &cancel_flag).await?, None),
        // Model nie podaje, jaki język usłyszał.
        Engine::Parakeet => (run_parakeet(&app, &models_dir, &inputs, &cancel_flag).await?, None),
        Engine::Whisper => {
            let model_path = model_path.ok_or_else(|| anyhow!("Brak poprawnego modelu Whisper."))?;
            let app_progress = app.clone();
            let cancel = cancel_flag.clone();
            tokio::task::spawn_blocking(move || {
                run_whisper(&model_path, device.as_deref(), &inputs, &language, vocabulary.as_deref(), &cancel, move |percent| {
                    let _ = app_progress.emit("transcription-progress", ProgressPayload { percent });
                })
            })
            .await
            .map_err(|e| anyhow!("Błąd zadania transkrypcji: {e}"))??
        }
    };

    super::live::log_event(
        &app,
        &format!("plik: {engine_name}, urządzenie {device_name}, mowa {audio_ms} ms, przepisane w {} ms (z wczytaniem modelu)", started.elapsed().as_millis()),
    );

    let mut whole: Option<(String, Vec<TranscriptSegment>)> = None;
    let (mut mic, mut system) = (Vec::new(), Vec::new());
    for (track, text, segments) in parts {
        match track {
            None => whole = Some((text, segments)),
            Some(Track::Mic) => mic = segments,
            Some(Track::System) => system = segments,
        }
    }

    let mut speakers_limit_ms = None;
    let mut diarized = false;
    if let (Some(num_speakers), Some(original)) = (speakers, original) {
        // Podana liczba mówców obejmuje użytkownika, jeśli odezwał się do mikrofonu.
        let num_speakers = num_speakers.map(|n| if mic.is_empty() { n } else { (n - 1).max(1) });
        let pro = license::current(&app).is_some();
        let usage = Usage::open(&app).ok();
        let granted = grant(pro, FREE_LIMITS_ENABLED, remaining_in(usage.as_ref(), Feature::Diarize));
        let limit_ms = diarize::limit_ms(granted);
        let audio_ms = original.len() as u64 / 16;
        let app_progress = app.clone();
        let turns = diarize::run(&app, &models_dir, &original, num_speakers, limit_ms, &cancel_flag, move |percent| {
            let _ = app_progress.emit("diarization-progress", ProgressPayload { percent });
        })
        .await?;
        // Użycie liczy się dopiero po udanym wyniku; błąd zapisu licznika nie psuje transkrypcji.
        if !pro && FREE_LIMITS_ENABLED && diarize::counts_as_full_use(granted, audio_ms) {
            if let Err(e) = usage.as_ref().map_or(Ok(()), |u| u.consume(Feature::Diarize)) {
                eprintln!("[usage] nie zapisano licznika: {e}");
            }
        }
        let count = turns.iter().map(|t| t.speaker).collect::<std::collections::BTreeSet<_>>().len();
        eprintln!("[diarize] {} wypowiedzi, {} mówców", turns.len(), count);
        system = diarize::split_by_speaker(system, &turns);
        whole = whole.map(|(text, segments)| (text, diarize::split_by_speaker(segments, &turns)));
        speakers_limit_ms = limit_ms.filter(|l| audio_ms > *l);
        diarized = true;
    }

    let (text, segments) = whole.unwrap_or_else(|| {
        let segments = merge_tracks(mic, system, diarized);
        let text = segments.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" ");
        (text, segments)
    });
    Ok(TranscriptionResult { text, segments, speakers_limit_ms, language: chosen.or(detected) })
}

/// Przygotowuje dźwięk do transkrypcji. `None`: nie ma w nim mowy.
/// Na osobnych ścieżkach wykrywanie mowy działa zawsze, także przy wyłączonym „Wycinaj ciszę”:
/// są na nich długie przerwy, w których Whisper gubi czasy i zmyśla tekst.
fn prepare_input(track: Option<Track>, audio: Vec<f32>, use_vad: bool, vad_model: Option<&std::path::Path>) -> Option<Input> {
    // Same zera: brak zgody na mikrofon albo nic nie grało.
    if track.is_some() && audio.iter().all(|s| *s == 0.0) {
        return None;
    }
    let (audio, spans) = match vad_model.filter(|_| use_vad || track.is_some()) {
        Some(model) => apply_vad(model, audio)?,
        None => (audio, Vec::new()),
    };
    Some(Input { track, audio, spans })
}

/// Jak `run_whisper`, ale silnikiem macOS (bez słownika). Postęp (0–100) liczony łącznie.
async fn run_apple(
    app: &AppHandle,
    inputs: &[Input],
    language: &str,
    cancel_flag: &Arc<AtomicBool>,
) -> Result<Vec<(Option<Track>, String, Vec<TranscriptSegment>)>> {
    let locale = apple_speech::locale_for(language).ok_or_else(|| anyhow!("Silnik macOS nie obsługuje języka {language}"))?;
    let total = inputs.iter().map(|i| i.audio.len()).sum::<usize>().max(1);
    let mut done = 0;
    let mut out = Vec::with_capacity(inputs.len());
    for input in inputs {
        let len = input.audio.len();
        let report = app.clone();
        let segments = apple_speech::transcribe(app, &input.audio, locale, cancel_flag, move |p| {
            let percent = ((done * 100 + len * p as usize) / total) as u8;
            let _ = report.emit("transcription-progress", ProgressPayload { percent });
        })
        .await?;
        let segments = apple_speech::remap(segments, &input.spans);
        let text = segments.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" ");
        out.push((input.track, text, segments));
        done += len;
    }
    let _ = app.emit("transcription-progress", ProgressPayload { percent: 100 });
    Ok(out)
}

/// Jak `run_apple`, ale modelem Parakeet na procesorze (bez słownika, język rozpoznaje sam).
async fn run_parakeet(
    app: &AppHandle,
    models_dir: &std::path::Path,
    inputs: &[Input],
    cancel_flag: &Arc<AtomicBool>,
) -> Result<Vec<(Option<Track>, String, Vec<TranscriptSegment>)>> {
    let total = inputs.iter().map(|i| i.audio.len()).sum::<usize>().max(1);
    let mut done = 0;
    let mut out = Vec::with_capacity(inputs.len());
    for input in inputs {
        let len = input.audio.len();
        let segments = parakeet::transcribe(app, models_dir, &input.audio, cancel_flag, |p| {
            let percent = ((done * 100 + len * p as usize) / total) as u8;
            let _ = app.emit("transcription-progress", ProgressPayload { percent });
        })
        .await?;
        let segments = apple_speech::remap(segments, &input.spans);
        let text = segments.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" ");
        out.push((input.track, text, segments));
        done += len;
    }
    let _ = app.emit("transcription-progress", ProgressPayload { percent: 100 });
    Ok(out)
}

/// Wynik `run_whisper`: tekst każdej ścieżki i język wykryty na najdłuższej z nich (tam jest najwięcej mowy).
type WhisperOutput = (Vec<(Option<Track>, String, Vec<TranscriptSegment>)>, Option<String>);

/// Przepisuje kolejno wszystkie wejścia jednym wczytanym modelem. Postęp (0–100) liczony łącznie.
fn run_whisper(
    model_path: &std::path::Path,
    device: Option<&str>,
    inputs: &[Input],
    language: &str,
    vocabulary: Option<&str>,
    cancel_flag: &Arc<AtomicBool>,
    on_progress: impl Fn(u8) + Clone + 'static,
) -> Result<WhisperOutput> {
    let model = model_path.to_str().ok_or_else(|| anyhow!("Nieprawidłowa ścieżka modelu"))?;
    let ctx = WhisperContext::new_with_params(model, devices::whisper_params(device))
        .map_err(|e| anyhow!("Nie można wczytać modelu: {e}"))?;
    // Słownik nazw i terminów jako podpowiedź (initial prompt).
    let initial_prompt = vocabulary.and_then(build_initial_prompt);
    let total = inputs.iter().map(|i| i.audio.len()).sum::<usize>().max(1);
    let mut done = 0;
    let mut out = Vec::with_capacity(inputs.len());
    let mut detected: Option<(usize, String)> = None;

    for input in inputs {
        let mut state = ctx.create_state().map_err(|e| anyhow!("Nie można utworzyć stanu: {e}"))?;
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        // Pusty język: auto-detekcja.
        params.set_language(Some(language).filter(|l| !l.is_empty()));
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        params.set_n_threads(num_cpus());
        params.set_translate(false);
        // Znaczniki czasu dla pojedynczych tokenów, z których składamy słowa.
        params.set_token_timestamps(true);
        if let Some(prompt) = initial_prompt.as_deref() {
            params.set_initial_prompt(prompt);
        }

        let report = on_progress.clone();
        let len = input.audio.len();
        params.set_progress_callback_safe(move |progress: i32| {
            report(((done * 100 + len * progress.clamp(0, 100) as usize) / total) as u8);
        });

        // Wskaźnik do flagi musi żyć przez cały czas trwania state.full().
        let flag_ptr = Arc::into_raw(cancel_flag.clone()) as *mut c_void;
        unsafe {
            params.set_abort_callback(Some(abort_callback_trampoline));
            params.set_abort_callback_user_data(flag_ptr);
        }
        let full_res = state.full(params, &input.audio);
        // Po zakończeniu (sukces lub błąd) odzyskaj wskaźnik, żeby uniknąć wycieku pamięci.
        unsafe {
            let _ = Arc::from_raw(flag_ptr as *const AtomicBool);
        }
        if cancel_flag.load(Ordering::Relaxed) {
            return Err(anyhow!("Transkrypcja anulowana"));
        }
        full_res.map_err(|e| anyhow!("Błąd transkrypcji: {e}"))?;

        let (text, segments) = collect_segments(&ctx, &state, &input.spans);
        // Ścieżka bez tekstu nie mówi nic o języku.
        if !text.trim().is_empty() && detected.as_ref().is_none_or(|(longest, _)| len > *longest) {
            if let Some(code) = whisper_rs::get_lang_str(state.full_lang_id_from_state()) {
                detected = Some((len, code.to_string()));
            }
        }
        out.push((input.track, text, segments));
        done += len;
    }
    on_progress(100);
    Ok((out, detected.map(|(_, code)| code)))
}

/// Składa segmenty obu ścieżek w jedną rozmowę według czasu (przy równym czasie najpierw mikrofon).
/// Użytkownik (mikrofon) to mówca 0, dźwięk systemowy to mówca 1, a po diaryzacji mówcy 1, 2…
fn merge_tracks(mut mic: Vec<TranscriptSegment>, mut system: Vec<TranscriptSegment>, diarized: bool) -> Vec<TranscriptSegment> {
    for s in &mut mic {
        s.track = Some(Track::Mic);
        s.speaker = Some(0);
    }
    for s in &mut system {
        s.track = Some(Track::System);
        s.speaker = if diarized { s.speaker.map(|id| id + 1) } else { Some(1) };
    }
    mic.append(&mut system);
    mic.sort_by_key(|s| s.start_ms);
    mic
}

/// Najmniejsza część nagrania, której wycięcie się opłaca: poniżej 5% ciszy zostawiamy całość
/// (sklejanie dodaje przerwy między fragmentami, a nic nie zyskujemy).
const MIN_VAD_CUT: f64 = 0.05;

/// Wykrywa mowę i wycina ciszę. Zwraca nagranie do transkrypcji i fragmenty do przeliczenia czasów
/// (pusta lista: nagranie bez zmian). `None`: nie ma mowy.
fn apply_vad(model: &std::path::Path, audio: Vec<f32>) -> Option<(Vec<f32>, Vec<Span>)> {
    let speech = match vad::detect_speech(model, &audio) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("[vad] pominięty: {e}");
            return Some((audio, Vec::new()));
        }
    };
    if speech.is_empty() {
        return None;
    }
    let (compacted, spans) = vad::compact(&audio, &speech, vad::GAP_SAMPLES);
    let speech_len: usize = spans.iter().map(|s| s.len).sum();
    let total = audio.len().max(1);
    eprintln!(
        "[vad] mowa {:.1} s z {:.1} s ({} fragmentów)",
        speech_len as f64 / vad::RATE as f64,
        total as f64 / vad::RATE as f64,
        spans.len()
    );
    if (total - speech_len.min(total)) as f64 / (total as f64) < MIN_VAD_CUT {
        return Some((audio, Vec::new()));
    }
    Some((compacted, spans))
}

/// Zbiera tekst i segmenty (ze słowami) z zakończonego przebiegu whispera.
fn collect_segments(
    ctx: &WhisperContext,
    state: &WhisperState,
    spans: &[Span],
) -> (String, Vec<TranscriptSegment>) {
    // Czasy z Whispera są na osi nagrania bez ciszy: przeliczamy na oryginał.
    let map = |t_ms: u64| vad::map_ms(t_ms, spans);
    let mut full_text = String::new();
    let mut segments = Vec::new();
    // Tokeny o id >= token_eot to tokeny specjalne (początek, koniec, znaczniki czasu).
    let token_eot = ctx.token_eot();

    for seg in state.as_iter() {
        if let Ok(raw) = seg.to_str() {
            let cleaned = raw.trim().to_string();
            if !cleaned.is_empty() {
                let start_ms = map((seg.start_timestamp().max(0) as u64) * 10);
                let end_ms = map((seg.end_timestamp().max(0) as u64) * 10);

                let mut raw_tokens = Vec::new();
                for i in 0..seg.n_tokens() {
                    let Some(tok) = seg.get_token(i) else { continue };
                    if tok.token_id() >= token_eot {
                        continue;
                    }
                    let Ok(bytes) = tok.to_bytes() else { continue };
                    let data = tok.token_data();
                    raw_tokens.push(RawToken {
                        bytes,
                        start_ms: map((data.t0.max(0) as u64) * 10),
                        end_ms: map((data.t1.max(0) as u64) * 10),
                        p: data.p,
                    });
                }
                let words = group_words(&raw_tokens, start_ms, end_ms);

                if !full_text.is_empty() {
                    full_text.push(' ');
                }
                full_text.push_str(&cleaned);
                segments.push(TranscriptSegment {
                    start_ms,
                    end_ms,
                    text: cleaned,
                    words,
                    speaker: None,
                    track: None,
                });
            }
        }
    }
    vad::fix_pause_times(&mut segments, spans);
    (full_text, segments)
}

pub(crate) fn num_cpus() -> i32 {
    std::thread::available_parallelism()
    .map(|n| n.get() as i32)
    .unwrap_or(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lista języków z interfejsu (`src/lib/languages.ts`): Whisper zna każdy kod.
    #[test]
    fn whisper_knows_every_listed_language() {
        let source = include_str!("../../../src/lib/languages.ts");
        let codes: Vec<&str> = source
            .lines()
            .filter(|l| l.contains("_LANGUAGES = ["))
            .flat_map(|l| l.split('"').skip(1).step_by(2))
            .collect();
        assert_eq!(codes.len(), 17, "{codes:?}");
        for code in codes {
            assert!(whisper_rs::get_lang_id(code).is_some(), "{code}");
        }
    }

    fn tok(text: &'static [u8], start_ms: u64, end_ms: u64) -> RawToken<'static> {
        RawToken { bytes: text, start_ms, end_ms, p: 0.5 }
    }

    #[test]
    fn groups_tokens_into_words_by_leading_space() {
        let t = [tok(b" Dzie", 0, 200), tok(b"\xc5\x84", 200, 300), tok(b" dobry", 300, 700), tok(b".", 700, 750)];
        let w = group_words(&t, 0, 1000);
        let texts: Vec<_> = w.iter().map(|w| w.text.as_str()).collect();
        assert_eq!(texts, ["Dzień", "dobry."]);
        assert_eq!((w[0].start_ms, w[0].end_ms), (0, 300));
        assert_eq!((w[1].start_ms, w[1].end_ms), (300, 750));
    }

    #[test]
    fn joins_a_letter_split_across_two_tokens() {
        // „ą” = C4 85, rozdzielone na dwa tokeny.
        let t = [tok(b" w\xc4", 0, 100), tok(b"\x85s", 100, 200)];
        let w = group_words(&t, 0, 200);
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].text, "wąs");
    }

    #[test]
    fn first_token_without_space_still_starts_a_word() {
        let w = group_words(&[tok(b"Hello", 0, 100), tok(b" world", 100, 200)], 0, 200);
        assert_eq!(w.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(), ["Hello", "world"]);
    }

    #[test]
    fn clamps_times_to_segment_and_keeps_them_ordered() {
        let t = [tok(b" a", 900, 2000), tok(b" b", 500, 600), tok(b" c", 1200, 1300)];
        let w = group_words(&t, 1000, 1500);
        for x in &w {
            assert!(x.start_ms >= 1000 && x.end_ms <= 1500 && x.start_ms <= x.end_ms, "{x:?}");
        }
        assert!(w.windows(2).all(|p| p[0].start_ms <= p[1].start_ms));
    }

    #[test]
    fn skips_empty_and_whitespace_only_tokens() {
        let w = group_words(&[tok(b"", 0, 0), tok(b" ", 0, 10), tok(b" ok", 10, 20)], 0, 20);
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].text, "ok");
    }

    #[test]
    fn empty_input_gives_no_words() {
        assert!(group_words(&[], 0, 100).is_empty());
    }

    #[test]
    fn segment_without_words_deserializes() {
        let s: TranscriptSegment = serde_json::from_str(r#"{"start_ms":0,"end_ms":10,"text":"x"}"#).unwrap();
        assert!(s.words.is_empty());
    }

    #[test]
    fn initial_prompt_empty_is_none() {
        assert_eq!(build_initial_prompt(""), None);
        assert_eq!(build_initial_prompt("  ,\n ; \r\n "), None);
    }

    #[test]
    fn initial_prompt_joins_items() {
        assert_eq!(
            build_initial_prompt("Kowalski, SiloWhisper\nBielik;RODO").as_deref(),
            Some("Kowalski, SiloWhisper, Bielik, RODO.")
        );
    }

    #[test]
    fn initial_prompt_cleans_items() {
        assert_eq!(build_initial_prompt("Bielik, bielik, BIELIK").as_deref(), Some("Bielik."));
        assert_eq!(build_initial_prompt("Jan \t  Kowalski\0").as_deref(), Some("Jan Kowalski."));
        assert_eq!(build_initial_prompt("Ko\0walski").as_deref(), Some("Ko walski."));
    }

    #[test]
    fn initial_prompt_respects_limit() {
        let raw: Vec<String> = (0..200).map(|i| format!("Żółć{i}")).collect();
        let p = build_initial_prompt(&raw.join(", ")).unwrap();
        assert!(p.chars().count() <= MAX_PROMPT_CHARS);
        assert!(p.ends_with("."));
        assert!(!p.contains(", ."));

        let long = "ą".repeat(1000);
        let p = build_initial_prompt(&long).unwrap();
        assert_eq!(p.chars().count(), MAX_PROMPT_CHARS);
        assert!(p.ends_with('.'));
    }

    /// Cały plik z VAD przez prawdziwy model: wypisuje segmenty i słowa z czasami.
    /// Uruchom: AI_TRANSKRYPT_TEST_MODEL=... AI_TRANSKRYPT_TEST_WAV=... cargo test real_model_file_with_vad -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_model_file_with_vad() {
        let model = std::env::var("AI_TRANSKRYPT_TEST_MODEL").expect("AI_TRANSKRYPT_TEST_MODEL");
        let wav = std::env::var("AI_TRANSKRYPT_TEST_WAV").expect("AI_TRANSKRYPT_TEST_WAV");
        let audio = decode_to_16k_mono(std::path::Path::new(&wav)).unwrap();
        let vad_model = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(vad::MODEL_FILE);
        let (compacted, spans) = apply_vad(&vad_model, audio).unwrap();
        let ctx = WhisperContext::new_with_params(&model, devices::whisper_params(None)).unwrap();
        let mut state = ctx.create_state().unwrap();
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        let lang = std::env::var("AI_TRANSKRYPT_TEST_LANG").unwrap_or_else(|_| "pl".into());
        params.set_language(Some(&lang));
        params.set_token_timestamps(true);
        params.set_n_threads(num_cpus());
        state.full(params, &compacted).unwrap();
        let (_, segments) = collect_segments(&ctx, &state, &spans);
        // AI_TRANSKRYPT_TEST_OUT: zapis {"segments":[...]} do porównania silników (scripts/wer.py).
        if let Ok(out) = std::env::var("AI_TRANSKRYPT_TEST_OUT") {
            let json = serde_json::json!({ "segments": segments });
            std::fs::write(out, json.to_string()).unwrap();
            return;
        }
        for s in &segments {
            for w in &s.words {
                eprintln!("    {:>6}-{:<6} {}", w.start_ms, w.end_ms, w.text);
            }
        }
    }

    /// VAD na prawdziwym modelu: 15 s ciszy wstawione w środek nagrania musi zniknąć z transkrypcji,
    /// a czasy segmentów i słów po ciszy muszą wskazywać miejsce w oryginale (przesunięte o 15 s).
    /// Uruchom: AI_TRANSKRYPT_TEST_MODEL=... AI_TRANSKRYPT_TEST_WAV=... cargo test real_model_vad -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_model_vad_keeps_original_timestamps() {
        let model = std::env::var("AI_TRANSKRYPT_TEST_MODEL").expect("AI_TRANSKRYPT_TEST_MODEL");
        let wav = std::env::var("AI_TRANSKRYPT_TEST_WAV").expect("AI_TRANSKRYPT_TEST_WAV");
        let speech = decode_to_16k_mono(std::path::Path::new(&wav)).unwrap();
        let half = speech.len().min(16_000 * 40) / 2;
        let silence_ms = 15_000u64;
        let mut audio = speech[..half].to_vec();
        audio.extend(std::iter::repeat(0.0f32).take(16 * silence_ms as usize));
        audio.extend_from_slice(&speech[half..half * 2]);
        let cut_ms = (half / 16) as u64;

        let vad_model = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(vad::MODEL_FILE);
        let (compacted, spans) = apply_vad(&vad_model, audio.clone()).unwrap();
        eprintln!("oryginał {} s, po VAD {} s, fragmenty {:?}", audio.len() / 16_000, compacted.len() / 16_000, spans);
        assert!(compacted.len() + 16_000 * 10 < audio.len(), "VAD nie wyciął ciszy");

        let ctx = WhisperContext::new_with_params(&model, devices::whisper_params(None)).unwrap();
        let mut state = ctx.create_state().unwrap();
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_language(Some("pl"));
        params.set_token_timestamps(true);
        state.full(params, &compacted).unwrap();
        let (_, segments) = collect_segments(&ctx, &state, &spans);
        for s in &segments {
            eprintln!("[{}-{}] {}", s.start_ms, s.end_ms, s.text);
        }
        // Nic nie może zaczynać się w środku wstawionej ciszy (z zapasem 1 s na brzegi).
        for s in &segments {
            for w in &s.words {
                assert!(
                    !(w.start_ms > cut_ms + 1000 && w.start_ms < cut_ms + silence_ms - 1000),
                    "słowo {:?} w {} ms leży w ciszy {}-{}",
                    w.text, w.start_ms, cut_ms, cut_ms + silence_ms
                );
            }
        }
        let last = segments.last().unwrap();
        assert!(last.end_ms > cut_ms + silence_ms, "czasy po ciszy nie są przesunięte: koniec {} ms", last.end_ms);
    }

    /// Prawdziwy model i nagranie. Uruchom: AI_TRANSKRYPT_TEST_MODEL=... AI_TRANSKRYPT_TEST_WAV=... cargo test -- --ignored
    #[test]
    #[ignore]
    fn real_model_gives_word_timestamps() {
        let model = std::env::var("AI_TRANSKRYPT_TEST_MODEL").expect("AI_TRANSKRYPT_TEST_MODEL");
        let wav = std::env::var("AI_TRANSKRYPT_TEST_WAV").expect("AI_TRANSKRYPT_TEST_WAV");
        let audio = decode_to_16k_mono(std::path::Path::new(&wav)).unwrap();
        let audio = &audio[..audio.len().min(16_000 * 30)];
        let ctx = WhisperContext::new_with_params(&model, devices::whisper_params(None)).unwrap();
        let mut state = ctx.create_state().unwrap();
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_language(Some("pl"));
        params.set_token_timestamps(true);
        state.full(params, audio).unwrap();
        let (text, segments) = collect_segments(&ctx, &state, &[]);
        for s in &segments {
            eprintln!("[{}-{}] {}", s.start_ms, s.end_ms, s.text);
            for w in &s.words {
                eprintln!("    {:>6}-{:<6} {:.2} {}", w.start_ms, w.end_ms, w.p, w.text);
            }
        }
        assert!(!text.is_empty());
        for s in &segments {
            assert!(!s.words.is_empty(), "segment bez słów: {}", s.text);
            let joined = s.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
            assert_eq!(joined.split_whitespace().collect::<Vec<_>>(), s.text.split_whitespace().collect::<Vec<_>>());
            assert!(s.words.iter().all(|w| w.start_ms >= s.start_ms && w.end_ms <= s.end_ms));
            assert!(!joined.contains('\u{FFFD}'), "zepsute znaki: {joined}");
        }
    }

    fn at(start_ms: u64, text: &str, speaker: Option<u32>) -> TranscriptSegment {
        TranscriptSegment { start_ms, end_ms: start_ms + 500, text: text.into(), words: vec![], speaker, track: None }
    }

    #[test]
    fn merged_tracks_are_ordered_by_time_and_labeled() {
        let mic = vec![at(2000, "ja1", None), at(9000, "ja2", None)];
        let sys = vec![at(0, "film1", None), at(2000, "film2", None), at(5000, "film3", None)];
        let out = merge_tracks(mic, sys, false);
        let got: Vec<_> = out.iter().map(|s| (s.text.as_str(), s.speaker, s.track)).collect();
        assert_eq!(got, [
            ("film1", Some(1), Some(Track::System)),
            ("ja1", Some(0), Some(Track::Mic)),
            ("film2", Some(1), Some(Track::System)),
            ("film3", Some(1), Some(Track::System)),
            ("ja2", Some(0), Some(Track::Mic)),
        ]);
    }

    #[test]
    fn diarized_system_speakers_are_numbered_after_the_user() {
        let sys = vec![at(0, "a", Some(0)), at(1000, "b", Some(1)), at(2000, "c", None)];
        let out = merge_tracks(vec![], sys, true);
        assert_eq!(out.iter().map(|s| s.speaker).collect::<Vec<_>>(), [Some(1), Some(2), None]);
    }

    #[test]
    fn track_survives_history_json_and_old_entries_still_load() {
        let seg = &merge_tracks(vec![at(0, "a", None)], vec![], false)[0];
        let json = serde_json::to_string(seg).unwrap();
        assert!(json.contains(r#""track":"mic""#), "{json}");
        assert_eq!(serde_json::from_str::<TranscriptSegment>(&json).unwrap().track, Some(Track::Mic));
        let old = r#"{"start_ms":0,"end_ms":1,"text":"x"}"#;
        assert_eq!(serde_json::from_str::<TranscriptSegment>(old).unwrap().track, None);
    }

    #[test]
    fn silent_track_is_skipped() {
        assert!(prepare_input(Some(Track::Mic), vec![0.0; 16_000], false, None).is_none());
        assert!(prepare_input(None, vec![0.0; 16_000], false, None).is_some());
    }

    /// Prawdziwe ścieżki mikrofonu i systemu. Uruchom:
    /// AI_TRANSKRYPT_TEST_MIC=... AI_TRANSKRYPT_TEST_SYS=... AI_TRANSKRYPT_TEST_MODEL=... \
    ///   cargo test separate_tracks_from_files -- --ignored --nocapture
    #[test]
    #[ignore]
    fn separate_tracks_from_files() {
        let env = |k: &str| PathBuf::from(std::env::var(k).expect(k));
        let dir = std::env::temp_dir().join(format!("silowhisper-e2e-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let out = dir.join("out.wav");
        capture_mix::mix_wav_files(&env("AI_TRANSKRYPT_TEST_MIC"), &env("AI_TRANSKRYPT_TEST_SYS"), &out).unwrap();
        let (mic, sys) = capture_mix::read_tracks(&out).unwrap();
        let vad_model = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(vad::MODEL_FILE);
        let inputs: Vec<Input> = [(Track::Mic, mic), (Track::System, sys)]
            .into_iter()
            .filter_map(|(t, a)| prepare_input(Some(t), a, true, Some(&vad_model)))
            .collect();
        let cancel = Arc::new(AtomicBool::new(false));
        let (parts, _) = run_whisper(&env("AI_TRANSKRYPT_TEST_MODEL"), None, &inputs, "pl", None, &cancel, |_| {}).unwrap();
        let (mut mic, mut sys) = (vec![], vec![]);
        for (t, _, segs) in parts {
            if t == Some(Track::Mic) { mic = segs } else { sys = segs }
        }
        for s in merge_tracks(mic, sys, false) {
            eprintln!("[{:>5.1}-{:>5.1}] {:?}: {}", s.start_ms as f64 / 1e3, s.end_ms as f64 / 1e3, s.track.unwrap(), s.text);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
