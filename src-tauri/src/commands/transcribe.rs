use crate::audio::decode::decode_to_16k_mono;
use crate::commands::{diarize, license};
use crate::commands::vad::{self, Span};
use crate::commands::model::{find_model_spec, is_model_file_valid, models_dir, AVAILABLE_MODELS};
use crate::AppState;
use anyhow::{anyhow, Result};
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState};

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
}

// Funkcja trampoliny – wywoływana przez Whisper w trakcie obliczeń
extern "C" fn abort_callback_trampoline(user_data: *mut c_void) -> bool {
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
) -> Result<TranscriptionResult, String> {
    let speakers = diarize.unwrap_or(false).then_some(num_speakers.filter(|n| *n > 0));
    transcribe_inner(app, path, language, model_id, vocabulary, vad.unwrap_or(true), speakers)
    .await
    .map_err(|e| e.to_string())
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

    let requested_spec = model_id
    .as_deref()
    .and_then(find_model_spec)
    .or_else(|| find_model_spec("small"))
    .unwrap();

    let model_path = std::iter::once(requested_spec)
    .chain(AVAILABLE_MODELS.iter())
    .map(|spec| (models_dir.join(spec.filename), spec))
    .find(|(path, spec)| is_model_file_valid(path, spec))
    .map(|(path, _)| path)
    .ok_or_else(|| {
        anyhow!(
            "Brak poprawnego modelu Whisper w {}. Pobierz model ponownie w menedżerze modeli.",
            models_dir.display()
        )
    })?;

    if speakers.is_some() && diarize::model_paths(&models_dir).is_none() {
        return Err(anyhow!("Brak modeli rozpoznawania mówców. Pobierz je w oknie „Modele”."));
    }

    // Dekodowanie audio (blokujące – przenieś do spawn_blocking)
    let app_clone = app.clone();
    let audio_samples = tokio::task::spawn_blocking(move || decode_to_16k_mono(&file_path))
    .await
    .map_err(|e| anyhow!("Błąd zadania dekodowania: {e}"))??;

    if audio_samples.is_empty() {
        return Err(anyhow!("Brak danych audio"));
    }

    // Jeśli użytkownik anulował już na etapie dekodowania
    if cancel_flag.load(Ordering::Relaxed) {
        return Err(anyhow!("Transkrypcja anulowana"));
    }

    let diarize_cancel = cancel_flag.clone();
    // Diaryzacja idzie na całym nagraniu (czasy segmentów są już przeliczone na oryginał).
    let original = speakers.is_some().then(|| audio_samples.clone());

    // Wycinanie ciszy (Silero VAD): Whisper dostaje tylko mowę, czasy przeliczamy z powrotem.
    // Błąd VAD nie psuje transkrypcji: wtedy idzie całe nagranie.
    let vad_model = app.path().resource_dir().ok().map(|d| d.join(vad::MODEL_FILE));
    let (audio_samples, spans): (Vec<f32>, Vec<Span>) = match vad_model.filter(|p| use_vad && p.exists()) {
        Some(model) => tokio::task::spawn_blocking(move || apply_vad(&model, audio_samples))
            .await
            .map_err(|e| anyhow!("Błąd zadania VAD: {e}"))??,
        None => (audio_samples, Vec::new()),
    };

    // Transkrypcja
    let app_clone2 = app_clone.clone();
    let result = tokio::task::spawn_blocking(move || -> Result<TranscriptionResult> {
        let ctx = WhisperContext::new_with_params(
            model_path.to_str().unwrap(),
                                                  WhisperContextParameters::default(),
        )
        .map_err(|e| anyhow!("Nie można wczytać modelu: {e}"))?;

        let mut state = ctx
        .create_state()
        .map_err(|e| anyhow!("Nie można utworzyć stanu: {e}"))?;

        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        if language.is_empty() {
            params.set_language(None); // auto-detekcja
        } else {
            params.set_language(Some(&language));
        }
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        params.set_n_threads(num_cpus());
        params.set_translate(false);
        // Znaczniki czasu dla pojedynczych tokenów, z których składamy słowa.
        params.set_token_timestamps(true);
        // Słownik nazw i terminów jako podpowiedź (initial prompt).
        let initial_prompt = vocabulary.as_deref().and_then(build_initial_prompt);
        if let Some(prompt) = initial_prompt.as_deref() {
            params.set_initial_prompt(prompt);
        }

        // Callback progresu
        let app_for_cb = app_clone2.clone();
        params.set_progress_callback_safe(move |progress: i32| {
            let percent = (progress.clamp(0, 100)) as u8;
            let _ = app_for_cb.emit("transcription-progress", ProgressPayload { percent });
        });

        // Przygotuj wskaźnik do flagi – musi żyć przez cały czas trwania state.full()
        let flag_ptr = Arc::into_raw(cancel_flag.clone()) as *mut c_void;

        unsafe {
            params.set_abort_callback(Some(abort_callback_trampoline));
            params.set_abort_callback_user_data(flag_ptr);
        }

        let full_res = state.full(params, &audio_samples);

        // Po zakończeniu (sukces lub błąd) – odzyskaj wskaźnik, żeby uniknąć wycieku pamięci
        unsafe {
            let _ = Arc::from_raw(flag_ptr as *const AtomicBool);
        }

        if cancel_flag.load(Ordering::Relaxed) {
            return Err(anyhow!("Transkrypcja anulowana"));
        }

        full_res.map_err(|e| anyhow!("Błąd transkrypcji: {e}"))?;

        let (full_text, segments) = collect_segments(&ctx, &state, &spans);

        let _ = app_clone2.emit(
            "transcription-progress",
            ProgressPayload { percent: 100 },
        );

        Ok(TranscriptionResult {
            text: full_text,
            segments,
            speakers_limit_ms: None,
        })
    })
    .await
    .map_err(|e| anyhow!("Błąd zadania transkrypcji: {e}"))??;

    let (Some(num_speakers), Some(original)) = (speakers, original) else {
        return Ok(result);
    };
    let limit_ms = diarize::limit_ms(license::current(&app).is_some());
    let audio_ms = original.len() as u64 / 16;
    let app_progress = app.clone();
    let turns = diarize::run(&app, &models_dir, &original, num_speakers, limit_ms, &diarize_cancel, move |percent| {
        let _ = app_progress.emit("diarization-progress", ProgressPayload { percent });
    })
    .await?;
    let count = turns.iter().map(|t| t.speaker).collect::<std::collections::BTreeSet<_>>().len();
    eprintln!("[diarize] {} wypowiedzi, {} mówców", turns.len(), count);
    Ok(TranscriptionResult {
        text: result.text,
        segments: diarize::split_by_speaker(result.segments, &turns),
        speakers_limit_ms: limit_ms.filter(|l| audio_ms > *l),
    })
}

/// Zbiera tekst i segmenty (ze słowami) z zakończonego przebiegu whispera.
/// Najmniejsza część nagrania, której wycięcie się opłaca: poniżej 5% ciszy zostawiamy całość
/// (sklejanie dodaje przerwy między fragmentami, a nic nie zyskujemy).
const MIN_VAD_CUT: f64 = 0.05;

/// Wykrywa mowę i wycina ciszę. Zwraca nagranie do transkrypcji i fragmenty do przeliczenia czasów
/// (pusta lista: nagranie bez zmian). Bez wykrytej mowy zwraca błąd.
fn apply_vad(model: &std::path::Path, audio: Vec<f32>) -> Result<(Vec<f32>, Vec<Span>)> {
    let speech = match vad::detect_speech(model, &audio) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("[vad] pominięty: {e}");
            return Ok((audio, Vec::new()));
        }
    };
    if speech.is_empty() {
        return Err(anyhow!("Nie wykryto mowy w nagraniu. Wyłącz „Wycinaj ciszę”, jeśli to pomyłka."));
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
        return Ok((audio, Vec::new()));
    }
    Ok((compacted, spans))
}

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
                });
            }
        }
    }
    vad::fix_pause_times(&mut segments, spans);
    (full_text, segments)
}

fn num_cpus() -> i32 {
    std::thread::available_parallelism()
    .map(|n| n.get() as i32)
    .unwrap_or(4)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let ctx = WhisperContext::new_with_params(&model, WhisperContextParameters::default()).unwrap();
        let mut state = ctx.create_state().unwrap();
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        let lang = std::env::var("AI_TRANSKRYPT_TEST_LANG").unwrap_or_else(|_| "pl".into());
        params.set_language(Some(&lang));
        params.set_token_timestamps(true);
        state.full(params, &compacted).unwrap();
        let (_, segments) = collect_segments(&ctx, &state, &spans);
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

        let ctx = WhisperContext::new_with_params(&model, WhisperContextParameters::default()).unwrap();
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
        let ctx = WhisperContext::new_with_params(&model, WhisperContextParameters::default()).unwrap();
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
}
