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

/// Koniec kawałka model uznaje za koniec zdania: stawia kropkę i zaczyna dalej wielką literą.
/// Dlatego miejsce cięcia przepisujemy drugi raz z dźwiękiem z obu stron i bierzemy z niego tylko
/// kropkę i wielkość litery. Słowa zostają z kawałka: ten sam kontekst dodany do kawałków
/// psuł je (nagranie pl2-fleurs: WER 8,2–9,3% wobec 7,1%).
const SEAM_BEFORE: usize = 8 * RATE;
const SEAM_AFTER: usize = 4 * RATE;
/// Po takiej przerwie kropka na końcu kawałka jest prawdziwa, więc nie sprawdzamy.
const REAL_PAUSE_MS: u64 = 1000;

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

struct Token {
    start: u64,
    end: u64,
    permille: u32,
    text: String,
}

/// Przepisuje `samples[from..to]`; czasy tokenów w ms od początku nagrania.
fn decode(engine: &OfflineRecognizer, samples: &[f32], from: usize, to: usize) -> Result<Vec<Token>, String> {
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
    let token = |(i, text): (usize, &String)| {
        let start = ms(starts[i]);
        // Bez długości tokenu: trwa do następnego.
        let end = match durations.get(i) {
            Some(d) => ms(starts[i] + d.max(0.0)),
            None => starts.get(i + 1).map_or(limit, |s| ms(*s)),
        };
        let p = r.ys_log_probs.get(i).map_or(1.0, |l| l.exp().clamp(0.0, 1.0));
        Token { start, end: end.max(start), permille: (p * 1000.0).round() as u32, text: text.replace(['\n', '\r'], " ") }
    };
    Ok(r.tokens.iter().enumerate().map(token).collect())
}

fn ends_sentence(text: &str) -> bool {
    text.trim_end().ends_with(['.', '?', '!', '…'])
}

/// Co przepis miejsca cięcia mówi o słowie zaczynającym się po `cut` ms: `None`, gdy to nowe zdanie
/// albo nie wiadomo; inaczej (czy przed nim jest przecinek, czy pisać je małą literą).
fn continuation(seam: &[Token], cut: u64) -> Option<(bool, bool)> {
    let next = seam.iter().position(|t| t.start >= cut && t.text.starts_with(' '))?;
    let before = seam[..next].last()?;
    if ends_sentence(&before.text) {
        return None;
    }
    let lower = seam[next].text.trim_start().starts_with(char::is_lowercase);
    Some((before.text.ends_with(','), lower))
}

/// Łączy zdanie przecięte między kawałkami: usuwa kropkę z końca `left` i zmienia wielką literę w `right`.
fn join(left: &mut Vec<Token>, right: &mut [Token], comma: bool, lower: bool) {
    if let Some(last) = left.last_mut().filter(|t| ends_sentence(&t.text)) {
        last.text.truncate(last.text.trim_end_matches(['.', '?', '!', '…', ' ']).len());
        if comma {
            last.text.push(',');
        }
        if last.text.is_empty() {
            left.pop();
        }
    }
    if let Some(first) = right.first_mut().filter(|_| lower) {
        first.text = lowercase_first(&first.text);
    }
}

/// Zamienia pierwszą literę na małą, spacja na początku tokenu zostaje.
fn lowercase_first(token: &str) -> String {
    let at = token.find(|c: char| c != ' ').unwrap_or(token.len());
    let mut rest = token[at..].chars();
    match rest.next() {
        Some(c) => format!("{}{}{}", &token[..at], c.to_lowercase(), rest.as_str()),
        None => token.to_string(),
    }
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
    let mut write = |tokens: &[Token], percent: usize| -> std::io::Result<()> {
        let mut o = out.lock();
        for t in tokens {
            writeln!(o, "K {} {} {} {}", t.start, t.end, t.permille, t.text)?;
        }
        count += tokens.len();
        writeln!(o, "P {percent}")?;
        o.flush()
    };
    let parts = chunks(&samples);
    // Poprzedni kawałek czeka na sprawdzenie, czy jego zdanie trwa dalej.
    let mut left: Vec<Token> = Vec::new();
    for (n, &(from, to)) in parts.iter().enumerate() {
        let mut right = decode(&engine, &samples, from, to)?;
        // Kawałek zaczyna się w ciszy, więc nie dokleja się do poprzedniego słowa.
        if let Some(first) = right.first_mut().filter(|t| n > 0 && !t.text.starts_with(' ')) {
            first.text.insert(0, ' ');
        }
        if let (Some(a), Some(b)) = (left.last(), right.first()) {
            if !(ends_sentence(&a.text) && b.start.saturating_sub(a.end) >= REAL_PAUSE_MS) {
                let seam = decode(&engine, &samples, from.saturating_sub(SEAM_BEFORE), (from + SEAM_AFTER).min(samples.len()))?;
                if let Some((comma, lower)) = continuation(&seam, (from * 1000 / RATE) as u64) {
                    join(&mut left, &mut right, comma, lower);
                }
            }
        }
        write(&left, n * 100 / parts.len()).map_err(|e| e.to_string())?;
        left = right;
    }
    write(&left, 100).map_err(|e| e.to_string())?;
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

    fn tokens(t: &[(&str, u64)]) -> Vec<Token> {
        t.iter().map(|(text, start)| Token { start: *start, end: start + 80, permille: 1000, text: text.to_string() }).collect()
    }

    fn text(t: &[Token]) -> String {
        t.iter().map(|t| t.text.as_str()).collect()
    }

    #[test]
    fn seam_tells_whether_the_sentence_goes_on() {
        let seam = |t: &[(&str, u64)]| continuation(&tokens(t), 1000);
        assert_eq!(seam(&[(" ludzie", 500), (" przez", 1000)]), Some((false, true)));
        assert_eq!(seam(&[(" Mass", 500), (",", 700), (" czyli", 1100)]), Some((true, true)));
        assert_eq!(seam(&[(" pan", 500), (" Ku", 1000), ("bą", 1100)]), Some((false, false)));
        assert_eq!(seam(&[(" koniec", 500), (".", 700), (" Nowe", 1100)]), None);
        assert_eq!(seam(&[(" tylko", 500), (" przed", 900), ("tem", 1000)]), None);
        assert_eq!(seam(&[(" tylko", 1500)]), None);
        assert_eq!(seam(&[]), None);
    }

    #[test]
    fn joining_changes_only_punctuation_and_case() {
        let (mut a, mut b) = (tokens(&[(" ludzie", 0), (".", 1)]), tokens(&[(" Przez", 2)]));
        join(&mut a, &mut b, false, true);
        assert_eq!(text(&a) + &text(&b), " ludzie przez");
        let (mut a, mut b) = (tokens(&[(" Mass.", 0)]), tokens(&[(" Czy", 2), ("li", 3)]));
        join(&mut a, &mut b, true, true);
        assert_eq!(text(&a) + &text(&b), " Mass, czyli");
        let (mut a, mut b) = (tokens(&[(" pan", 0)]), tokens(&[(" Kubą", 2)]));
        join(&mut a, &mut b, false, false);
        assert_eq!(text(&a) + &text(&b), " pan Kubą");
    }

    #[test]
    fn lowercases_only_the_first_letter() {
        assert_eq!(lowercase_first(" Przez"), " przez");
        assert_eq!(lowercase_first(" Łódź AI"), " łódź AI");
        assert_eq!(lowercase_first("Z"), "z");
        assert_eq!(lowercase_first(" "), " ");
        assert_eq!(lowercase_first(""), "");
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
