//! Wbudowany silnik rozpoznawania mowy macOS 26+ (SpeechAnalyzer) jako opcja zamiast Whispera.
//! Tylko angielski i niemiecki; nie zna polskiego i nie korzysta ze słownika (docs/apple-speech-proba.md).
//! Sidecar `ai-transkrypt-apple-speech` z sidecars/apple-speech (scripts/build-apple-speech.sh).

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use anyhow::{anyhow, Result};
use tauri::AppHandle;
use tauri_plugin_shell::process::CommandEvent;
use tauri_plugin_shell::ShellExt;

use crate::commands::transcribe::TranscriptSegment;
use crate::commands::vad::{self, Span};

/// Nazwa sidecara (`externalBin` w tauri.macos.conf.json).
const SIDECAR_NAME: &str = "ai-transkrypt-apple-speech";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Whisper,
    Apple,
    /// Parakeet v3 na procesorze (zob. `parakeet`).
    Parakeet,
}

/// Silnik Apple tylko na Macu, gdy użytkownik go wybrał, język to EN/DE i silnik działa.
/// „Automatycznie” (pusty język) i każdy inny język zostają przy Whisperze.
pub fn engine_for(os_is_macos: bool, prefer_apple: bool, language: &str, apple_ok: bool) -> Engine {
    if os_is_macos && prefer_apple && apple_ok && locale_for(language).is_some() {
        Engine::Apple
    } else {
        Engine::Whisper
    }
}

/// Język programu → język silnika Apple; `None`: Apple go nie obsługuje.
pub fn locale_for(language: &str) -> Option<&'static str> {
    match language {
        "en" => Some("en-US"),
        "de" => Some("de-DE"),
        _ => None,
    }
}

#[derive(serde::Deserialize)]
struct Output {
    segments: Vec<TranscriptSegment>,
}

/// Wyjście sidecara: `{"segments":[{start_ms,end_ms,text,words:[{start_ms,end_ms,text,p}]}]}`.
pub fn parse_output(json: &str) -> Result<Vec<TranscriptSegment>> {
    serde_json::from_str::<Output>(json.trim())
        .map(|o| o.segments)
        .map_err(|e| anyhow!("Nieczytelny wynik silnika Apple: {e}"))
}

/// Czasy z nagrania bez ciszy → czasy w oryginale (jak w Whisperze).
pub fn remap(mut segments: Vec<TranscriptSegment>, spans: &[Span]) -> Vec<TranscriptSegment> {
    if spans.is_empty() {
        return segments;
    }
    let map = |t: u64| vad::map_ms(t, spans);
    for s in &mut segments {
        s.start_ms = map(s.start_ms);
        s.end_ms = map(s.end_ms);
        for w in &mut s.words {
            w.start_ms = map(w.start_ms);
            w.end_ms = map(w.end_ms);
        }
    }
    vad::fix_pause_times(&mut segments, spans);
    segments
}

/// WAV 16 kHz, mono, 16 bitów z próbek f32 (−1…1, wartości spoza zakresu przycinane).
pub fn wav_bytes(samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&16_000u32.to_le_bytes());
    out.extend_from_slice(&32_000u32.to_le_bytes()); // bajty na sekundę
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

/// Wiersz `progress N` z stderr sidecara.
pub fn parse_progress(line: &str) -> Option<u8> {
    line.trim().strip_prefix("progress ")?.parse::<u32>().ok().map(|p| p.min(100) as u8)
}

/// Czy silnik Apple działa na tym komputerze (macOS 26+ i angielski dostępny).
#[tauri::command]
pub async fn apple_speech_available(app: AppHandle) -> bool {
    if !cfg!(target_os = "macos") {
        return false;
    }
    let Ok(cmd) = app.shell().sidecar(SIDECAR_NAME) else { return false };
    match tokio::time::timeout(Duration::from_secs(20), cmd.args(["check", "en-US"]).output()).await {
        Ok(Ok(out)) => {
            let answer = String::from_utf8_lossy(&out.stdout);
            matches!(answer.trim(), "ok" | "needs-download")
        }
        _ => false,
    }
}

/// Przepisuje dźwięk 16 kHz mono silnikiem Apple. Czasy są na osi `samples` (bez przeliczania VAD).
/// Brakujący język macOS pobiera sam przy pierwszym użyciu. Ustawiona flaga `cancel` przerywa proces.
pub async fn transcribe(
    app: &AppHandle,
    samples: &[f32],
    locale: &str,
    cancel: &AtomicBool,
    progress: impl Fn(u8),
) -> Result<Vec<TranscriptSegment>> {
    let input = tempfile::Builder::new()
        .prefix("silowhisper-apple-")
        .suffix(".wav")
        .tempfile()
        .map_err(|e| anyhow!("Nie można utworzyć pliku tymczasowego: {e}"))?;
    std::fs::write(input.path(), wav_bytes(samples)).map_err(|e| anyhow!("Nie można zapisać dźwięku: {e}"))?;

    let (mut rx, child) = app
        .shell()
        .sidecar(SIDECAR_NAME)
        .map_err(|e| anyhow!("Brak silnika macOS: {e}"))?
        .args(["transcribe".to_string(), input.path().to_string_lossy().into_owned(), locale.to_string()])
        .spawn()
        .map_err(|e| anyhow!("Nie można uruchomić silnika macOS: {e}"))?;
    let mut child = Some(child);

    let mut stdout = Vec::new();
    let mut stderr_buf = String::new();
    let mut errors = String::new();
    let mut exit_code = None;
    loop {
        if cancel.load(Ordering::Relaxed) {
            if let Some(c) = child.take() {
                let _ = c.kill();
            }
            return Err(anyhow!("Transkrypcja anulowana"));
        }
        let event = match tokio::time::timeout(Duration::from_millis(200), rx.recv()).await {
            Ok(Some(ev)) => ev,
            Ok(None) => break,
            Err(_) => continue,
        };
        match event {
            CommandEvent::Stdout(bytes) => stdout.extend_from_slice(&bytes),
            CommandEvent::Stderr(bytes) => {
                stderr_buf.push_str(&String::from_utf8_lossy(&bytes));
                while let Some(nl) = stderr_buf.find('\n') {
                    let line: String = stderr_buf.drain(..=nl).collect();
                    match parse_progress(&line) {
                        Some(p) => progress(p),
                        None if errors.len() < 4096 => errors.push_str(&line),
                        None => {}
                    }
                }
            }
            CommandEvent::Terminated(p) => {
                exit_code = p.code;
                break;
            }
            _ => {}
        }
    }
    if exit_code != Some(0) {
        errors.push_str(&stderr_buf);
        let msg = errors.trim();
        return Err(anyhow!(
            "Silnik macOS nie powiódł się (kod {}){}{}",
            exit_code.map(|c| c.to_string()).unwrap_or_else(|| "?".into()),
            if msg.is_empty() { "" } else { ": " },
            msg
        ));
    }
    parse_output(&String::from_utf8_lossy(&stdout))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::transcribe::{TranscriptSegment, TranscriptWord};
    use crate::commands::vad::Span;

    #[test]
    fn apple_only_when_chosen_on_mac_for_english_or_german() {
        assert_eq!(engine_for(true, true, "en", true), Engine::Apple);
        assert_eq!(engine_for(true, true, "de", true), Engine::Apple);
        assert_eq!(engine_for(true, true, "pl", true), Engine::Whisper);
        assert_eq!(engine_for(true, true, "", true), Engine::Whisper);
        assert_eq!(engine_for(true, true, "en", false), Engine::Whisper);
        assert_eq!(engine_for(false, true, "en", true), Engine::Whisper);
        assert_eq!(engine_for(true, false, "en", true), Engine::Whisper);
    }

    #[test]
    fn locales_for_supported_languages() {
        assert_eq!(locale_for("en"), Some("en-US"));
        assert_eq!(locale_for("de"), Some("de-DE"));
        assert_eq!(locale_for("pl"), None);
        assert_eq!(locale_for(""), None);
    }

    #[test]
    fn parses_sidecar_json() {
        let json = r#"{"segments":[{"text":"Hello, this is a test.","words":[{"text":"Hello,","start_ms":0,"end_ms":600,"p":0.914},{"text":"this","start_ms":600,"end_ms":1020,"p":0.755}],"start_ms":0,"end_ms":3900}]}"#;
        let segs = parse_output(json).unwrap();
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].text, "Hello, this is a test.");
        assert_eq!(segs[0].words[1], TranscriptWord { start_ms: 600, end_ms: 1020, text: "this".into(), p: 0.755 });
        assert!(segs[0].speaker.is_none() && segs[0].track.is_none());
        assert!(parse_output("").is_err());
        assert!(parse_output("{\"x\":1}").is_err());
    }

    #[test]
    fn remap_moves_times_back_to_original_recording() {
        // 1 s mowy, 10 s ciszy wyciętej, potem mowa: czas 1500 ms po wycięciu to 11 500 ms w oryginale.
        let spans = vec![
            Span { orig_start: 0, out_start: 0, len: 16_000 },
            Span { orig_start: 16_000 * 11, out_start: 16_000, len: 16_000 * 5 },
        ];
        let seg = TranscriptSegment {
            start_ms: 1500,
            end_ms: 2000,
            text: "later".into(),
            words: vec![TranscriptWord { start_ms: 1500, end_ms: 2000, text: "later".into(), p: 0.9 }],
            speaker: None,
            track: None,
        };
        let out = remap(vec![seg], &spans);
        assert_eq!((out[0].start_ms, out[0].end_ms), (11_500, 12_000));
        assert_eq!((out[0].words[0].start_ms, out[0].words[0].end_ms), (11_500, 12_000));
        // Bez wycinania ciszy czasy zostają.
        let seg = TranscriptSegment { start_ms: 5, end_ms: 9, text: "x".into(), words: vec![], speaker: None, track: None };
        assert_eq!(remap(vec![seg], &[])[0].start_ms, 5);
    }

    #[test]
    fn wav_header_is_16k_mono_pcm16() {
        let wav = wav_bytes(&[0.0, 1.0, -1.0, 2.0]);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(u16::from_le_bytes([wav[22], wav[23]]), 1); // mono
        assert_eq!(u32::from_le_bytes([wav[24], wav[25], wav[26], wav[27]]), 16_000);
        assert_eq!(u16::from_le_bytes([wav[34], wav[35]]), 16); // bity na próbkę
        assert_eq!(wav.len(), 44 + 4 * 2);
        let sample = |i: usize| i16::from_le_bytes([wav[44 + 2 * i], wav[45 + 2 * i]]);
        assert_eq!((sample(0), sample(1), sample(2), sample(3)), (0, i16::MAX, -i16::MAX, i16::MAX));
    }

    #[test]
    fn progress_lines_are_parsed() {
        assert_eq!(parse_progress("progress 42"), Some(42));
        assert_eq!(parse_progress("progress 150"), Some(100));
        assert_eq!(parse_progress("Błąd"), None);
    }
}
