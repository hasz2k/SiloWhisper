//! Wycinanie ciszy przed transkrypcją (Silero VAD z whisper.cpp).
//!
//! VAD wbudowany w `FullParams` przelicza na oryginalną oś czasu tylko segmenty, a nie słowa,
//! więc ciszę wycinamy sami: zostawiamy fragmenty z mową (z krótką przerwą między nimi)
//! i przeliczamy wszystkie czasy, także słów, z powrotem na oryginalne nagranie.

use crate::commands::diarize::ends_sentence;
use crate::commands::transcribe::{TranscriptSegment, TranscriptWord};
use anyhow::{anyhow, Result};
use std::path::Path;
use whisper_rs::{WhisperVadContext, WhisperVadContextParams, WhisperVadParams};

/// Model Silero VAD dołączony do aplikacji (ścieżka względem `resource_dir`).
pub const MODEL_FILE: &str = "resources/vad/ggml-silero-v5.1.2.bin";

/// Próbek na sekundę (Whisper pracuje na 16 kHz).
pub const RATE: usize = 16_000;
/// Przerwa wstawiana między fragmentami mowy (0,2 s ciszy): Whisper lepiej dzieli wtedy zdania.
pub const GAP_SAMPLES: usize = RATE / 5;

/// Fragment mowy w nagraniu po wycięciu ciszy: `len` próbek od `out_start` pochodzi z `orig_start` w oryginale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub orig_start: usize,
    pub out_start: usize,
    pub len: usize,
}

/// Skleja fragmenty mowy `speech` (zakresy próbek [start, end) w oryginale) w jedno nagranie,
/// z `gap` próbkami ciszy (0.0) między kolejnymi fragmentami (nie przed pierwszym ani po ostatnim).
/// Zakresy są najpierw obcinane do długości `samples`, puste i odwrócone pomijane, sortowane po początku,
/// a nachodzące na siebie lub stykające się łączone w jeden. Zwraca nagranie i listę fragmentów.
pub fn compact(samples: &[f32], speech: &[(usize, usize)], gap: usize) -> (Vec<f32>, Vec<Span>) {
    let len = samples.len();
    let mut r: Vec<(usize, usize)> = speech.iter().map(|&(a, b)| (a.min(len), b.min(len))).filter(|&(a, b)| a < b).collect();
    r.sort_by_key(|x| x.0);
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (a, b) in r {
        if let Some(last) = merged.last_mut() {
            if a <= last.1 {
                last.1 = last.1.max(b);
                continue;
            }
        }
        merged.push((a, b));
    }
    let mut out: Vec<f32> = Vec::new();
    let mut spans: Vec<Span> = Vec::new();
    for (k, &(a, b)) in merged.iter().enumerate() {
        if k > 0 {
            out.resize(out.len() + gap, 0.0);
        }
        spans.push(Span { orig_start: a, out_start: out.len(), len: b - a });
        out.extend_from_slice(&samples[a..b]);
    }
    (out, spans)
}

/// Przelicza czas w ms z nagrania po wycięciu ciszy na czas w ms w oryginale.
/// Wewnątrz fragmentu: przesunięcie o (orig_start - out_start). W przerwie między fragmentami
/// i po ostatnim: koniec poprzedniego fragmentu w oryginale. Przed pierwszym: jego początek.
/// Bez fragmentów: czas bez zmian. Liczy na próbkach (ms * 16), wynik z powrotem w ms (dzielenie całkowite).
pub fn map_ms(t_ms: u64, spans: &[Span]) -> u64 {
    if spans.is_empty() { return t_ms; }
    let t = (t_ms as usize) * 16;
    let mut prev_end = spans[0].orig_start;
    for sp in spans {
        if t < sp.out_start {
            return (prev_end / 16) as u64;
        }
        if t < sp.out_start + sp.len {
            return ((sp.orig_start + t - sp.out_start) / 16) as u64;
        }
        prev_end = sp.orig_start + sp.len;
    }
    (prev_end / 16) as u64
}

/// Zapas dźwięku zostawiany przed i po każdym fragmencie mowy.
pub const SPEECH_PAD_MS: u64 = 300;
/// Najkrótsza wycięta przerwa, przy której poprawiamy czasy słów.
const MIN_FIX_GAP_MS: u64 = 300;
/// Jak blisko końca fragmentu (zapas + typowe przesunięcie Whispera) może leżeć początek
/// zdania, które naprawdę pada dopiero po pauzie.
const EARLY_START_MS: u64 = SPEECH_PAD_MS + 500;

/// Poprawia czasy słów przy wyciętych pauzach. Whisper podaje czasy z przesunięciem do około 0,5 s,
/// więc słowo na styku fragmentów rozciąga się po przeliczeniu na całą pauzę („and” 20,7–26,1 s).
/// Takie słowo trafia na jedną stronę pauzy: razem z początkiem zdania tuż przed nim na prawą,
/// a w środku zdania tam, gdzie ma więcej mowy. Granice segmentów idą za słowami.
pub fn fix_pause_times(segments: &mut [TranscriptSegment], spans: &[Span]) {
    for pair in spans.windows(2) {
        let left_end = ((pair[0].orig_start + pair[0].len) / 16) as u64;
        let right_start = (pair[1].orig_start / 16) as u64;
        if right_start < left_end + MIN_FIX_GAP_MS {
            continue;
        }
        let mut words: Vec<&mut TranscriptWord> = segments.iter_mut().flat_map(|s| s.words.iter_mut()).collect();
        let Some(k) = words.iter().position(|w| w.start_ms <= left_end && w.end_ms >= right_start) else {
            continue;
        };
        // Początek zdania tuż przed pauzą: wszystkie słowa od niego do k leżą przy końcu fragmentu.
        let sentence = (0..=k).rev().find(|&i| i == 0 || ends_sentence(words[i - 1]));
        let first = sentence.filter(|&i| words[i].start_ms + EARLY_START_MS >= left_end);
        let speech_end = left_end.saturating_sub(SPEECH_PAD_MS);
        let speech_start = right_start + SPEECH_PAD_MS;
        let left = speech_end.saturating_sub(words[k].start_ms);
        let right = words[k].end_ms.saturating_sub(speech_start);
        let goes_right = first.is_some() || right > left || (right == left && !ends_sentence(words[k]));
        if goes_right {
            // Nie później niż następne słowo, żeby czasy się nie cofały.
            let next = words.get(k + 1).map_or(u64::MAX, |w| w.start_ms);
            let start = speech_start.min(next).max(right_start);
            for w in &mut words[first.unwrap_or(k)..=k] {
                w.start_ms = start;
                w.end_ms = w.end_ms.max(start);
            }
            // Słowa nachodzące na przesunięte też nie mogą zaczynać się przed nimi.
            for w in words[k + 1..].iter_mut().take_while(|w| w.start_ms < start) {
                w.start_ms = start;
                w.end_ms = w.end_ms.max(start);
            }
        } else {
            words[k].end_ms = left_end;
        }
        for seg in segments.iter_mut() {
            let (Some(a), Some(b)) = (seg.words.first(), seg.words.last()) else { continue };
            if seg.start_ms <= left_end && a.start_ms >= right_start {
                seg.start_ms = a.start_ms;
            }
            if seg.end_ms >= right_start && b.end_ms <= left_end {
                seg.end_ms = b.end_ms;
            }
        }
    }
}

/// Fragmenty mowy w nagraniu 16 kHz jako zakresy próbek [start, end).
/// Ustawienia ostrożne: lepiej zostawić trochę ciszy niż uciąć początek lub koniec słowa.
pub fn detect_speech(model_path: &Path, samples: &[f32]) -> Result<Vec<(usize, usize)>> {
    detect_speech_with(model_path, samples, THRESHOLD)
}

/// Próg prawdopodobieństwa mowy. Domyślne 0,5 z whisper.cpp gubiło krótkie, ciche słowa
/// (test 2026-12-11: „Konstanty” między pauzami); lepiej zostawić trochę ciszy niż uciąć słowo.
pub const THRESHOLD: f32 = 0.35;

fn detect_speech_with(model_path: &Path, samples: &[f32], threshold: f32) -> Result<Vec<(usize, usize)>> {
    let path = model_path
        .to_str()
        .ok_or_else(|| anyhow!("Nieprawidłowa ścieżka modelu VAD"))?;
    let mut ctx_params = WhisperVadContextParams::new();
    // Model ma niecały 1 MB: procesor wystarczy, a omijamy możliwe kłopoty ze sterownikami GPU.
    ctx_params.set_use_gpu(false);
    // Jeden wątek: graf jest tak mały, że kilka wątków głównie czeka na siebie nawzajem
    // (4 rdzenie, 60 s dźwięku: 4 wątki 53 s, jeden 0,9 s, wynik identyczny).
    ctx_params.set_n_threads(1);
    let mut ctx = WhisperVadContext::new(path, ctx_params)
        .map_err(|e| anyhow!("Nie można wczytać modelu VAD: {e}"))?;
    let mut params = WhisperVadParams::new();
    params.set_threshold(threshold);
    params.set_min_speech_duration(250);
    params.set_min_silence_duration(500);
    params.set_speech_pad(SPEECH_PAD_MS as i32);
    let segments = ctx
        .segments_from_samples(params, samples)
        .map_err(|e| anyhow!("Błąd VAD: {e}"))?;
    // Czasy VAD są w setnych sekundy: 1 cs = 160 próbek przy 16 kHz.
    Ok(segments
        .map(|seg| {
            let start = (seg.start.max(0.0) * 160.0).floor() as usize;
            let end = (seg.end.max(0.0) * 160.0).ceil() as usize;
            (start, end)
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(n: usize) -> Vec<f32> {
        (0..n).map(|i| i as f32).collect()
    }

    /// Fragmenty mowy wykryte w pliku WAV 16 kHz mono. Uruchom:
    /// AI_TRANSKRYPT_TEST_WAV=... cargo test vad_segments_for_file -- --ignored --nocapture
    #[test]
    #[ignore]
    fn vad_segments_for_file() {
        let wav = std::env::var("AI_TRANSKRYPT_TEST_WAV").expect("AI_TRANSKRYPT_TEST_WAV");
        let audio = crate::audio::decode::decode_to_16k_mono(Path::new(&wav)).unwrap();
        let model = Path::new(env!("CARGO_MANIFEST_DIR")).join(MODEL_FILE);
        for th in [0.5f32, 0.4, 0.35, 0.3, 0.25, 0.2] {
            let segs = detect_speech_with(&model, &audio, th).unwrap();
            let txt: Vec<String> = segs
                .iter()
                .map(|(a, b)| format!("{:.1}-{:.1}", *a as f64 / RATE as f64, *b as f64 / RATE as f64))
                .collect();
            eprintln!("próg {th}: {}", txt.join(" "));
        }
    }

    fn tseg(words: &[(&str, u64, u64)], start_ms: u64, end_ms: u64) -> TranscriptSegment {
        let words: Vec<_> = words
            .iter()
            .map(|&(t, a, b)| TranscriptWord { start_ms: a, end_ms: b, text: t.into(), p: 0.9 })
            .collect();
        let text = words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
        TranscriptSegment { start_ms, end_ms, text, words, speaker: None, track: None }
    }
    fn ospan(a_ms: usize, b_ms: usize) -> Span {
        Span { orig_start: a_ms * 16, out_start: 0, len: (b_ms - a_ms) * 16 }
    }
    fn times(s: &TranscriptSegment) -> Vec<(&str, u64, u64)> {
        s.words.iter().map(|w| (w.text.as_str(), w.start_ms, w.end_ms)).collect()
    }

    /// Nagranie z Maca 2026-12-12: pauzy 11,5–14,7 s i 20,3–26,1 s.
    #[test]
    fn sentence_start_before_a_pause_moves_after_it() {
        let spans = [ospan(9_100, 12_000), ospan(14_500, 20_720), ospan(26_000, 40_000)];
        let mut s = vec![
            tseg(&[("it.", 11_070, 11_380), ("Good", 11_420, 11_980), ("work.", 11_980, 15_480), ("An", 15_570, 15_760)], 7_600, 15_760),
            tseg(&[("days.\"", 20_240, 20_570), ("And", 20_720, 20_720), ("an", 20_720, 26_090), ("advanced", 26_090, 26_590)], 16_400, 28_280),
        ];
        fix_pause_times(&mut s, &spans);
        assert_eq!(times(&s[0]), [("it.", 11_070, 11_380), ("Good", 14_800, 14_800), ("work.", 14_800, 15_480), ("An", 15_570, 15_760)]);
        assert_eq!(times(&s[1]), [("days.\"", 20_240, 20_570), ("And", 26_090, 26_090), ("an", 26_090, 26_090), ("advanced", 26_090, 26_590)]);
    }

    #[test]
    fn word_on_a_pause_inside_a_sentence_goes_to_the_side_with_more_speech() {
        let spans = [ospan(0, 5_000), ospan(9_000, 12_000)];
        // Koniec zdania przed pauzą zostaje po lewej; segment też nie sięga już za pauzę.
        let mut s = vec![tseg(&[("idziemy", 3_000, 3_600), ("do", 3_600, 3_900), ("domu.", 3_900, 9_100)], 3_000, 9_100), tseg(&[("Tak.", 9_300, 9_900)], 9_100, 9_900)];
        fix_pause_times(&mut s, &spans);
        assert_eq!(times(&s[0])[2], ("domu.", 3_900, 5_000));
        assert_eq!(s[0].end_ms, 5_000);
        assert_eq!((s[1].start_ms, s[1].end_ms), (9_100, 9_900));
        // Słowo w większości po pauzie przechodzi na prawo, wcześniejsze zostają.
        let mut s = vec![tseg(&[("idziemy", 3_000, 3_600), ("do", 4_650, 10_000), ("domu.", 10_000, 10_500)], 3_000, 10_500)];
        fix_pause_times(&mut s, &spans);
        assert_eq!(times(&s[0])[..2], [("idziemy", 3_000, 3_600), ("do", 9_300, 10_000)]);
    }

    #[test]
    fn words_overlapping_a_moved_word_do_not_go_back_in_time() {
        let mut s = vec![tseg(&[("Koniec.", 4_000, 4_500), ("No", 4_700, 9_400), ("tak", 4_900, 9_500), ("jest.", 9_600, 9_900)], 4_000, 9_900)];
        fix_pause_times(&mut s, &[ospan(0, 5_000), ospan(9_000, 12_000)]);
        assert_eq!(times(&s[0])[1..], [("No", 9_000, 9_400), ("tak", 9_000, 9_500), ("jest.", 9_600, 9_900)]);
    }

    #[test]
    fn segment_start_follows_its_first_word_and_short_gaps_are_left_alone() {
        let mut s = vec![tseg(&[("Koniec.", 4_000, 4_600)], 4_000, 4_800), tseg(&[("No", 4_800, 9_200), ("właśnie.", 9_400, 10_000)], 4_800, 10_000)];
        fix_pause_times(&mut s, &[ospan(0, 5_000), ospan(9_000, 12_000)]);
        assert_eq!((s[1].start_ms, s[1].words[0].start_ms), (9_300, 9_300));
        assert_eq!((s[0].start_ms, s[0].end_ms), (4_000, 4_800));
        let mut s = vec![tseg(&[("raz", 4_900, 5_300)], 4_900, 5_300)];
        fix_pause_times(&mut s, &[ospan(0, 5_000), ospan(5_200, 8_000)]);
        assert_eq!(times(&s[0]), [("raz", 4_900, 5_300)]);
        fix_pause_times(&mut s, &[]);
        assert_eq!(times(&s[0]), [("raz", 4_900, 5_300)]);
    }

    #[test]
    fn compact_joins_speech_with_gaps() {
        let (out, spans) = compact(&s(20), &[(2, 5), (10, 12)], 2);
        assert_eq!(out, vec![2.0, 3.0, 4.0, 0.0, 0.0, 10.0, 11.0]);
        assert_eq!(
            spans,
            vec![
                Span { orig_start: 2, out_start: 0, len: 3 },
                Span { orig_start: 10, out_start: 5, len: 2 }
            ]
        );
    }

    #[test]
    fn compact_clamps_sorts_merges_and_skips_empty() {
        let (out, spans) = compact(&s(10), &[(8, 50), (1, 3), (2, 4), (4, 5), (6, 6), (7, 5)], 1);
        // (1,3),(2,4),(4,5) -> (1,5); (6,6) puste; (7,5) odwrócone; (8,50) -> (8,10)
        assert_eq!(out, vec![1.0, 2.0, 3.0, 4.0, 0.0, 8.0, 9.0]);
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[1], Span { orig_start: 8, out_start: 5, len: 2 });
        let (out, spans) = compact(&s(10), &[], 3);
        assert!(out.is_empty() && spans.is_empty());
    }

    #[test]
    fn map_inside_gap_before_and_after() {
        // Mowa: 1,0-2,0 s i 5,0-6,0 s oryginału; przerwa 0,2 s.
        let spans = [
            Span { orig_start: 16_000, out_start: 0, len: 16_000 },
            Span { orig_start: 80_000, out_start: 19_200, len: 16_000 },
        ];
        assert_eq!(map_ms(0, &spans), 1000);
        assert_eq!(map_ms(500, &spans), 1500);
        assert_eq!(map_ms(1100, &spans), 2000); // w przerwie -> koniec poprzedniego
        assert_eq!(map_ms(1200, &spans), 5000); // początek drugiego
        assert_eq!(map_ms(1700, &spans), 5500);
        assert_eq!(map_ms(9999, &spans), 6000); // po końcu -> koniec ostatniego
        assert_eq!(map_ms(42, &[]), 42);
    }
}
