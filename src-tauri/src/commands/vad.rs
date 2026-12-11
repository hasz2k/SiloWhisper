//! Wycinanie ciszy przed transkrypcją (Silero VAD z whisper.cpp).
//!
//! VAD wbudowany w `FullParams` przelicza na oryginalną oś czasu tylko segmenty, a nie słowa,
//! więc ciszę wycinamy sami: zostawiamy fragmenty z mową (z krótką przerwą między nimi)
//! i przeliczamy wszystkie czasy, także słów, z powrotem na oryginalne nagranie.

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
    ctx_params.set_n_threads(4);
    let mut ctx = WhisperVadContext::new(path, ctx_params)
        .map_err(|e| anyhow!("Nie można wczytać modelu VAD: {e}"))?;
    let mut params = WhisperVadParams::new();
    params.set_threshold(threshold);
    params.set_min_speech_duration(250);
    params.set_min_silence_duration(500);
    params.set_speech_pad(300);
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
