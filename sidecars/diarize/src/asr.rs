//! Tryb transkrypcji modelem Parakeet TDT (`--asr`).
//!
//! Użycie: ai-transkrypt-diarize --asr --encoder PLIK --decoder PLIK --joiner PLIK --tokens PLIK --input PLIK
//! Wyjście (stdout, wiersz po wierszu):
//!   `P <procent>`                          postęp 0–100
//!   `K <start_ms> <end_ms> <promile> <token>`  token z pewnością w promilach; spacja na początku tokenu zaczyna słowo
//!   `DONE <liczba tokenów>`                koniec

use sherpa_onnx::{OfflineRecognizer, OfflineRecognizerConfig, OfflineTransducerModelConfig};
use std::io::Write;

const RATE: usize = 16_000;
/// Okno pomiaru głośności: 100 ms.
const WINDOW: usize = RATE / 10;
/// Model dostaje kawałki 15–30 s: krótsze psują język, a z całym długim nagraniem pamięć rośnie do kilku GB.
const MIN_WINDOWS: usize = 150;
const MAX_WINDOWS: usize = 300;

/// Dzieli nagranie na kawałki (początek, koniec w próbkach) w najcichszych miejscach.
pub fn chunks(samples: &[f32]) -> Vec<(usize, usize)> {
    let energy: Vec<f32> = samples.chunks(WINDOW).map(|w| w.iter().map(|s| s.abs()).sum()).collect();
    // Cisza ma trwać ok. 0,3 s, żeby nie ciąć w krótkiej przerwie między głoskami.
    let around = |i: usize| energy[i.saturating_sub(1)..(i + 2).min(energy.len())].iter().sum::<f32>();
    let mut out = Vec::new();
    let mut from = 0;
    while from < energy.len() {
        let to = if energy.len() - from <= MAX_WINDOWS {
            energy.len()
        } else {
            (from + MIN_WINDOWS..from + MAX_WINDOWS)
                .min_by(|a, b| around(*a).total_cmp(&around(*b)))
                .unwrap_or(from + MAX_WINDOWS)
        };
        out.push((from * WINDOW, (to * WINDOW).min(samples.len())));
        from = to;
    }
    out
}

pub fn run(mut it: impl Iterator<Item = String>) -> Result<(), String> {
    let (mut encoder, mut decoder, mut joiner, mut tokens, mut input) = (None, None, None, None, None);
    while let Some(a) = it.next() {
        let slot = match a.as_str() {
            "--encoder" => &mut encoder,
            "--decoder" => &mut decoder,
            "--joiner" => &mut joiner,
            "--tokens" => &mut tokens,
            "--input" => &mut input,
            other => return Err(format!("nieznany argument: {other}")),
        };
        *slot = Some(it.next().ok_or_else(|| format!("brak wartości po {a}"))?);
    }
    let samples = crate::read_samples(&input.ok_or("brak --input")?)?;

    let mut config = OfflineRecognizerConfig::default();
    config.model_config.transducer = OfflineTransducerModelConfig {
        encoder: Some(encoder.ok_or("brak --encoder")?),
        decoder: Some(decoder.ok_or("brak --decoder")?),
        joiner: Some(joiner.ok_or("brak --joiner")?),
    };
    config.model_config.tokens = Some(tokens.ok_or("brak --tokens")?);
    config.model_config.model_type = Some("nemo_transducer".into());
    config.model_config.num_threads = crate::threads();
    let engine = OfflineRecognizer::create(&config).ok_or("nie można wczytać modelu Parakeet")?;

    let out = std::io::stdout();
    let mut count = 0usize;
    let parts = chunks(&samples);
    for (n, &(from, to)) in parts.iter().enumerate() {
        let stream = engine.create_stream();
        stream.accept_waveform(RATE as i32, &samples[from..to]);
        engine.decode(&stream);
        let r = stream.get_result().ok_or("transkrypcja nie powiodła się")?;
        let starts = r.timestamps.unwrap_or_default();
        if starts.len() != r.tokens.len() {
            return Err("model nie podał czasów słów".into());
        }
        let durations = r.durations.unwrap_or_default();
        let offset = (from * 1000 / RATE) as u64;
        let limit = (to * 1000 / RATE) as u64;
        let ms = |s: f32| (offset + (s.max(0.0) * 1000.0).round() as u64).min(limit);
        let mut o = out.lock();
        for (i, token) in r.tokens.iter().enumerate() {
            let start = ms(starts[i]);
            // Bez długości tokenu: trwa do następnego.
            let end = match durations.get(i) {
                Some(d) => ms(starts[i] + d.max(0.0)),
                None => starts.get(i + 1).map_or(limit, |s| ms(*s)),
            };
            let p = r.ys_log_probs.get(i).map_or(1.0, |l| l.exp().clamp(0.0, 1.0));
            let mut token = token.replace(['\n', '\r'], " ");
            // Nowy kawałek zaczyna się w ciszy, więc nie dokleja się do poprzedniego słowa.
            if i == 0 && n > 0 && !token.starts_with(' ') {
                token.insert(0, ' ');
            }
            writeln!(o, "K {start} {} {} {token}", end.max(start), (p * 1000.0).round() as u32).map_err(|e| e.to_string())?;
            count += 1;
        }
        writeln!(o, "P {}", (n + 1) * 100 / parts.len()).map_err(|e| e.to_string())?;
        o.flush().map_err(|e| e.to_string())?;
    }
    let mut o = out.lock();
    writeln!(o, "DONE {count}").map_err(|e| e.to_string())?;
    o.flush().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_and_empty_recordings_stay_whole() {
        assert!(chunks(&[]).is_empty());
        assert_eq!(chunks(&vec![0.1; 1000]), [(0, 1000)]);
        assert_eq!(chunks(&vec![0.1; 30 * RATE]), [(0, 30 * RATE)]);
    }

    #[test]
    fn long_recording_is_cut_in_silence_without_gaps() {
        let mut audio = vec![0.1f32; 70 * RATE + 123];
        // Cisza 20,0–20,5 s i 41,0–41,5 s.
        audio[20 * RATE..20 * RATE + RATE / 2].fill(0.0);
        audio[41 * RATE..41 * RATE + RATE / 2].fill(0.0);
        let c = chunks(&audio);
        assert_eq!(c.first().unwrap().0, 0);
        assert_eq!(c.last().unwrap().1, audio.len());
        for w in c.windows(2) {
            assert_eq!(w[0].1, w[1].0);
        }
        for (a, b) in &c {
            assert!(b - a <= 30 * RATE);
        }
        assert!((20 * RATE..=20 * RATE + RATE / 2).contains(&c[0].1), "{:?}", c);
        assert!((41 * RATE..=41 * RATE + RATE / 2).contains(&c[1].1), "{:?}", c);
    }
}
