//! Parakeet TDT 0.6B v3 (NVIDIA) jako opcja zamiast Whispera przy transkrypcji plików.
//! Działa na samym procesorze: robi mniej błędów niż Whisper Small i jest od niego szybszy
//! (pomiar w docs/PLAN.md). Nie korzysta ze słownika i nie podaje wykrytego języka.
//! Liczy go ten sam sidecar co mówców (sherpa-onnx, sidecars/diarize/src/asr.rs).

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use anyhow::{anyhow, Result};
use tauri::AppHandle;

use crate::commands::diarize::{ends_sentence, run_sidecar, samples_file};
use crate::commands::model::{is_model_file_valid, PARAKEET_MODELS};
use crate::commands::transcribe::{group_words, RawToken, TranscriptSegment, TranscriptWord};

/// Języki modelu według jego karty. Język rozpoznaje sam, wybór użytkownika nic mu nie podpowiada.
const LANGUAGES: [&str; 25] = [
    "bg", "hr", "cs", "da", "nl", "en", "et", "fi", "fr", "de", "el", "hu", "it", "lv", "lt", "mt", "pl", "pt", "ro",
    "sk", "sl", "es", "sv", "ru", "uk",
];

/// Czy model zna ten język; pusty = „Automatycznie”.
pub fn supports(language: &str) -> bool {
    language.is_empty() || LANGUAGES.contains(&language)
}

/// Pliki modelu w kolejności `PARAKEET_MODELS`; `None`, gdy któregoś brakuje albo jest uszkodzony.
pub fn model_paths(models_dir: &Path) -> Option<Vec<PathBuf>> {
    PARAKEET_MODELS
        .iter()
        .map(|spec| Some(models_dir.join(spec.filename)).filter(|p| is_model_file_valid(p, spec)))
        .collect()
}

/// Token z wyjścia sidecara: czasy w ms, pewność 0–1, tekst (spacja na początku zaczyna słowo).
#[derive(Debug, PartialEq)]
struct Token {
    start_ms: u64,
    end_ms: u64,
    p: f32,
    text: String,
}

#[derive(Debug, PartialEq)]
enum Line {
    Progress(u8),
    Token(Token),
    Done,
}

/// Wiersz `P n`, `K start koniec promile token` albo `DONE n`; inny lub uszkodzony: `None`.
fn parse_line(line: &str) -> Option<Line> {
    if let Some(p) = line.strip_prefix("P ") {
        return p.trim().parse::<u32>().ok().map(|p| Line::Progress(p.min(100) as u8));
    }
    if line.starts_with("DONE ") {
        return Some(Line::Done);
    }
    // Token to cała reszta wiersza, razem ze spacją na początku.
    let mut it = line.strip_prefix("K ")?.splitn(4, ' ');
    let start_ms = it.next()?.parse().ok()?;
    let end_ms = it.next()?.parse().ok()?;
    let permille: u32 = it.next()?.parse().ok()?;
    Some(Line::Token(Token { start_ms, end_ms, p: permille.min(1000) as f32 / 1000.0, text: it.next()?.to_string() }))
}

/// Dłuższa przerwa między słowami kończy fragment także w środku zdania.
const MAX_PAUSE_MS: u64 = 2000;
/// Najdłuższy fragment: model czasem nie stawia kropek.
const MAX_SEGMENT_MS: u64 = 30_000;

/// Dzieli słowa na fragmenty: jedno zdanie = jeden fragment.
fn segments(words: Vec<TranscriptWord>) -> Vec<TranscriptSegment> {
    let mut groups: Vec<Vec<TranscriptWord>> = Vec::new();
    for w in words {
        let new = groups.last().is_none_or(|g| {
            let last = &g[g.len() - 1];
            // Mała litera po kropce to skrót („np. kawa”), a nie koniec zdania.
            let sentence = ends_sentence(last) && !w.text.starts_with(char::is_lowercase);
            sentence
                || w.start_ms.saturating_sub(last.end_ms) >= MAX_PAUSE_MS
                || w.end_ms.saturating_sub(g[0].start_ms) > MAX_SEGMENT_MS
        });
        match groups.last_mut() {
            Some(g) if !new => g.push(w),
            _ => groups.push(vec![w]),
        }
    }
    groups
        .into_iter()
        .map(|words| TranscriptSegment {
            start_ms: words[0].start_ms,
            end_ms: words[words.len() - 1].end_ms,
            text: words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "),
            words,
            speaker: None,
            track: None,
        })
        .collect()
}

/// Przepisuje dźwięk 16 kHz mono. Czasy są na osi `samples` (bez przeliczania VAD).
pub async fn transcribe(
    app: &AppHandle,
    models_dir: &Path,
    samples: &[f32],
    cancel: &AtomicBool,
    progress: impl Fn(u8),
) -> Result<Vec<TranscriptSegment>> {
    let paths = model_paths(models_dir).ok_or_else(|| anyhow!("Brak modelu Parakeet. Pobierz go w Ustawieniach."))?;
    let input = samples_file(samples)?;
    let mut args = vec!["--asr".to_string()];
    for (name, path) in ["--encoder", "--decoder", "--joiner", "--tokens"].into_iter().zip(&paths) {
        args.extend([name.to_string(), path.to_string_lossy().into_owned()]);
    }
    args.extend(["--input".to_string(), input.path().to_string_lossy().into_owned()]);

    let mut tokens = Vec::new();
    let mut done = false;
    run_sidecar(app, args, cancel, "Transkrypcja modelem Parakeet", |line| match parse_line(line) {
        Some(Line::Progress(p)) => progress(p),
        Some(Line::Token(t)) => tokens.push(t),
        Some(Line::Done) => done = true,
        None => {}
    })
    .await?;
    if !done {
        return Err(anyhow!("Transkrypcja modelem Parakeet: niepełny wynik"));
    }
    Ok(segments(words(&tokens)))
}

fn words(tokens: &[Token]) -> Vec<TranscriptWord> {
    let raw: Vec<RawToken> = tokens
        .iter()
        .map(|t| RawToken { bytes: t.text.as_bytes(), start_ms: t.start_ms, end_ms: t.end_ms, p: t.p })
        .collect();
    group_words(&raw, 0, u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(lines: &[&str]) -> Vec<Token> {
        lines.iter().map(|l| match parse_line(l) { Some(Line::Token(t)) => t, other => panic!("{l}: {other:?}") }).collect()
    }

    fn word(text: &str, start_ms: u64, end_ms: u64) -> TranscriptWord {
        TranscriptWord { start_ms, end_ms, text: text.into(), p: 1.0 }
    }

    fn texts(s: &[TranscriptSegment]) -> Vec<&str> {
        s.iter().map(|s| s.text.as_str()).collect()
    }

    #[test]
    fn parses_lines_and_keeps_the_leading_space() {
        assert_eq!(parse_line("P 250"), Some(Line::Progress(100)));
        assert_eq!(parse_line("DONE 12"), Some(Line::Done));
        assert_eq!(parse_line("K 320 400 791  The"), Some(Line::Token(Token { start_ms: 320, end_ms: 400, p: 0.791, text: " The".into() })));
        assert_eq!(parse_line("K 1 2 1000 ł"), Some(Line::Token(Token { start_ms: 1, end_ms: 2, p: 1.0, text: "ł".into() })));
        for bad in ["", "K 1 2", "K a b c d", "P x", "T 1 2 3"] {
            assert_eq!(parse_line(bad), None, "{bad}");
        }
    }

    #[test]
    fn tokens_become_words_and_sentences() {
        let t = tokens(&["K 0 100 900  Dzi", "K 100 200 700 eń", "K 200 300 1000  dobry", "K 300 320 1000 .", "K 500 700 1000  Tak", "K 700 720 1000 ?"]);
        let s = segments(words(&t));
        assert_eq!(texts(&s), ["Dzień dobry.", "Tak?"]);
        assert_eq!((s[0].start_ms, s[0].end_ms, s[0].words.len()), (0, 320, 2));
        assert!((s[0].words[0].p - 0.8).abs() < 0.001);
        assert_eq!((s[1].start_ms, s[1].end_ms), (500, 720));
    }

    /// Cała droga na prawdziwym nagraniu: sidecar → słowa → zdania → SRT.
    /// PARAKEET_DIR=<katalog z plikami modelu> AI_TRANSKRYPT_TEST_WAV=... cargo test parakeet_file -- --ignored --nocapture
    #[test]
    #[ignore]
    fn parakeet_file_to_srt() {
        let dir = PathBuf::from(std::env::var("PARAKEET_DIR").expect("PARAKEET_DIR"));
        let wav = std::env::var("AI_TRANSKRYPT_TEST_WAV").expect("AI_TRANSKRYPT_TEST_WAV");
        let paths = model_paths(&dir).expect("komplet plików modelu");
        let audio = crate::audio::decode::decode_to_16k_mono(Path::new(&wav)).unwrap();
        let input = samples_file(&audio).unwrap();
        let sidecar = Path::new(env!("CARGO_MANIFEST_DIR")).join("../sidecars/diarize/target/release/ai-transkrypt-diarize");
        let out = std::process::Command::new(sidecar)
            .arg("--asr")
            .args(["--encoder".as_ref(), paths[0].as_os_str(), "--decoder".as_ref(), paths[1].as_os_str()])
            .args(["--joiner".as_ref(), paths[2].as_os_str(), "--tokens".as_ref(), paths[3].as_os_str()])
            .args(["--input".as_ref(), input.path().as_os_str()])
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        let text = String::from_utf8(out.stdout).unwrap();
        let lines: Vec<Line> = text.lines().filter_map(parse_line).collect();
        assert!(matches!(lines.last(), Some(Line::Done)));
        let tokens: Vec<Token> = lines.into_iter().filter_map(|l| if let Line::Token(t) = l { Some(t) } else { None }).collect();
        let s = segments(words(&tokens));
        assert!(!s.is_empty());
        for pair in s.windows(2) {
            assert!(pair[0].start_ms <= pair[1].start_ms);
        }
        assert!(s.last().unwrap().end_ms <= audio.len() as u64 / 16 + 1);
        println!("{} fragmentów\n{}", s.len(), crate::commands::export::build_srt(&s, &[]));
    }

    #[test]
    fn abbreviation_does_not_end_a_segment() {
        let s = segments(vec![word("Lubię", 0, 1), word("np.", 2, 3), word("kawę.", 4, 5), word("2", 6, 7), word("razy.", 8, 9)]);
        assert_eq!(texts(&s), ["Lubię np. kawę.", "2 razy."]);
    }

    #[test]
    fn long_pause_and_missing_punctuation_split_text() {
        let s = segments(vec![word("raz", 0, 500), word("dwa", 2499, 2600), word("trzy", 4600, 4700)]);
        assert_eq!(texts(&s), ["raz dwa", "trzy"]);
        let s = segments((0..100).map(|i| word("a", i * 1000, i * 1000 + 900)).collect());
        assert!(s.len() >= 4 && s.iter().all(|s| s.end_ms - s.start_ms <= MAX_SEGMENT_MS));
        assert_eq!(s.iter().map(|s| s.words.len()).sum::<usize>(), 100);
        assert!(segments(Vec::new()).is_empty());
    }

    /// Lista z interfejsu (`src/lib/languages.ts`): te same języki uznajemy za nieobsługiwane.
    #[test]
    fn interface_lists_the_same_unsupported_languages() {
        let source = include_str!("../../../src/lib/languages.ts");
        let codes = |marker: &str| -> Vec<&str> {
            source.lines().filter(|l| l.contains(marker)).flat_map(|l| l.split('"').skip(1).step_by(2)).collect()
        };
        let missing: Vec<&str> = codes("_LANGUAGES = [").into_iter().filter(|c| !supports(c)).collect();
        assert!(!missing.is_empty());
        assert_eq!(missing, codes("PARAKEET_UNSUPPORTED"));
        assert!(supports("") && supports("pl") && !supports("ja"));
    }
}
