//! Czytanie pliku WAV, który jest właśnie nagrywany: przy każdym wywołaniu tylko nowe próbki.
//! Rozmiar w nagłówku jest w trakcie nagrywania nieaktualny, więc go pomijamy i czytamy do końca pliku.
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

/// Format próbek z chunku `fmt `.
#[derive(Clone, Copy, Debug)]
struct Format {
    channels: usize,
    rate: u32,
    bits: u16,
    float: bool,
}

impl Format {
    fn frame_bytes(&self) -> usize {
        self.channels * (self.bits as usize / 8)
    }
}

pub struct WavTail {
    path: PathBuf,
    /// Format i początek danych, gdy nagłówek jest już kompletny.
    header: Option<(Format, u64)>,
    /// Ile bajtów danych (od początku chunku `data`) już przeczytano, łącznie z `pending`.
    consumed: u64,
    /// Bajty niepełnej ramki, czekające na resztę.
    pending: Vec<u8>,
    resampler: Option<Resampler>,
}

impl WavTail {
    pub fn new(path: PathBuf) -> Self {
        Self { path, header: None, consumed: 0, pending: Vec::new(), resampler: None }
    }

    /// Nowe próbki od ostatniego wywołania, jako mono 16 kHz. Pusto, gdy pliku albo nagłówka jeszcze nie ma.
    pub fn read_new(&mut self) -> std::io::Result<Vec<f32>> {
        let mut file = match File::open(&self.path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        if self.header.is_none() {
            let mut head = Vec::new();
            // Nagłówek z dodatkowymi chunkami rzadko przekracza kilka KB.
            (&mut file).take(64 * 1024).read_to_end(&mut head)?;
            match parse_header(&head) {
                Some(h) => {
                    self.resampler = Some(Resampler::new(h.0.rate));
                    self.header = Some(h);
                }
                None => return Ok(Vec::new()),
            }
        }
        let (format, data_start) = self.header.expect("nagłówek ustawiony wyżej");
        file.seek(SeekFrom::Start(data_start + self.consumed))?;
        let mut fresh = Vec::new();
        file.read_to_end(&mut fresh)?;
        self.consumed += fresh.len() as u64;
        self.pending.extend_from_slice(&fresh);

        let frame = format.frame_bytes();
        let whole = self.pending.len() / frame * frame;
        let mono: Vec<f32> = self.pending[..whole].chunks_exact(frame).map(|f| frame_to_mono(f, &format)).collect();
        self.pending.drain(..whole);
        Ok(self.resampler.as_mut().expect("ustawiony z nagłówkiem").push(&mono))
    }
}

/// Szuka chunków `fmt ` i `data`. Zwraca format i pozycję pierwszego bajtu danych.
fn parse_header(head: &[u8]) -> Option<(Format, u64)> {
    if head.len() < 12 || &head[0..4] != b"RIFF" || &head[8..12] != b"WAVE" {
        return None;
    }
    let u16_at = |i: usize| u16::from_le_bytes([head[i], head[i + 1]]);
    let u32_at = |i: usize| u32::from_le_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]);
    let mut pos = 12;
    let mut format = None;
    while pos + 8 <= head.len() {
        let id = &head[pos..pos + 4];
        let size = u32_at(pos + 4) as usize;
        let body = pos + 8;
        if id == b"data" {
            return format.map(|f| (f, body as u64));
        }
        if id == b"fmt " {
            if body + 16 > head.len() {
                return None;
            }
            let tag = u16_at(body);
            let channels = u16_at(body + 2) as usize;
            let rate = u32_at(body + 4);
            let bits = u16_at(body + 14);
            // 0xFFFE (extensible): podtyp w rozszerzeniu; 32 bity traktujemy wtedy jako float, jak ScreenCaptureKit.
            let float = tag == 3 || (tag == 0xFFFE && bits == 32);
            if channels == 0 || rate == 0 || !matches!(bits, 16 | 32) {
                return None;
            }
            format = Some(Format { channels, rate, bits, float });
        }
        // Chunki mają parzystą długość (bajt wyrównania).
        pos = body + size + (size & 1);
    }
    None
}

fn frame_to_mono(frame: &[u8], f: &Format) -> f32 {
    let step = f.bits as usize / 8;
    let sum: f32 = frame
        .chunks_exact(step)
        .map(|b| match (f.bits, f.float) {
            (16, _) => i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0,
            (32, true) => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            _ => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2147483648.0,
        })
        .sum();
    sum / f.channels as f32
}

/// Przeliczanie do 16 kHz z zachowaniem stanu między kolejnymi porcjami (bez dryfu długości).
struct Resampler {
    /// Ile próbek źródła przypada na jedną próbkę 16 kHz.
    ratio: f64,
    /// Pozycja następnej próbki wyjściowej względem początku `buf`.
    next: f64,
    buf: Vec<f32>,
}

impl Resampler {
    fn new(rate: u32) -> Self {
        Self { ratio: rate as f64 / 16000.0, next: 0.0, buf: Vec::new() }
    }

    fn push(&mut self, samples: &[f32]) -> Vec<f32> {
        if self.ratio == 1.0 {
            return samples.to_vec();
        }
        self.buf.extend_from_slice(samples);
        let mut out = Vec::new();
        while self.next + 1.0 < self.buf.len() as f64 {
            let i = self.next.floor() as usize;
            let frac = (self.next - i as f64) as f32;
            out.push(self.buf[i] * (1.0 - frac) + self.buf[i + 1] * frac);
            self.next += self.ratio;
        }
        let drop = (self.next.floor() as usize).min(self.buf.len());
        self.buf.drain(..drop);
        self.next -= drop as f64;
        out
    }
}

/// Przelicza próbki na 16 kHz (interpolacja liniowa). Wystarczy do podglądu na żywo.
pub fn resample_to_16k(samples: &[f32], rate: u32) -> Vec<f32> {
    Resampler::new(rate).push(samples)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn tmp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("silowhisper-tail-{}-{}.wav", name, std::process::id()))
    }

    fn spec(channels: u16, rate: u32) -> hound::WavSpec {
        hound::WavSpec { channels, sample_rate: rate, bits_per_sample: 16, sample_format: hound::SampleFormat::Int }
    }

    #[test]
    fn reads_samples_appended_in_parts() {
        let path = tmp("parts");
        let mut w = hound::WavWriter::create(&path, spec(1, 16000)).unwrap();
        for i in 0..1000 {
            w.write_sample((i % 100) as i16 * 100).unwrap();
        }
        w.flush().unwrap();
        let mut tail = WavTail::new(path.clone());
        let first = tail.read_new().unwrap();
        assert_eq!(first.len(), 1000);
        assert!((first[1] - 100.0 / 32768.0).abs() < 1e-3);
        assert!(tail.read_new().unwrap().is_empty());
        for _ in 0..500 {
            w.write_sample(0i16).unwrap();
        }
        w.flush().unwrap();
        assert_eq!(tail.read_new().unwrap().len(), 500);
        w.finalize().unwrap();
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn missing_file_is_empty_not_error() {
        let mut tail = WavTail::new(tmp("missing-never-created"));
        assert!(tail.read_new().unwrap().is_empty());
    }

    /// Zwykły nagłówek 44 bajty + dane, zbudowany ręcznie (opcjonalny chunk przed `data`).
    fn header(channels: u16, rate: u32, extra_chunk: Option<&[u8]>) -> Vec<u8> {
        let mut h = Vec::new();
        h.extend_from_slice(b"RIFF");
        h.extend_from_slice(&0u32.to_le_bytes());
        h.extend_from_slice(b"WAVE");
        h.extend_from_slice(b"fmt ");
        h.extend_from_slice(&16u32.to_le_bytes());
        h.extend_from_slice(&1u16.to_le_bytes());
        h.extend_from_slice(&channels.to_le_bytes());
        h.extend_from_slice(&rate.to_le_bytes());
        h.extend_from_slice(&(rate * channels as u32 * 2).to_le_bytes());
        h.extend_from_slice(&(channels * 2).to_le_bytes());
        h.extend_from_slice(&16u16.to_le_bytes());
        if let Some(body) = extra_chunk {
            h.extend_from_slice(b"LIST");
            h.extend_from_slice(&(body.len() as u32).to_le_bytes());
            h.extend_from_slice(body);
        }
        h.extend_from_slice(b"data");
        h.extend_from_slice(&0u32.to_le_bytes());
        h
    }

    #[test]
    fn waits_for_incomplete_header() {
        let path = tmp("header");
        let full = header(1, 16000, None);
        std::fs::write(&path, &full[..20]).unwrap();
        let mut tail = WavTail::new(path.clone());
        assert!(tail.read_new().unwrap().is_empty());
        let mut f = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
        f.write_all(&full[20..]).unwrap();
        f.write_all(&1000i16.to_le_bytes()).unwrap();
        f.flush().unwrap();
        assert_eq!(tail.read_new().unwrap().len(), 1);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn odd_trailing_byte_is_kept_for_next_read() {
        let path = tmp("odd");
        let mut bytes = header(1, 16000, None);
        let s = 1234i16.to_le_bytes();
        bytes.push(s[0]);
        std::fs::write(&path, &bytes).unwrap();
        let mut tail = WavTail::new(path.clone());
        assert!(tail.read_new().unwrap().is_empty());
        let mut f = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
        f.write_all(&[s[1]]).unwrap();
        f.flush().unwrap();
        let got = tail.read_new().unwrap();
        assert_eq!(got.len(), 1);
        assert!((got[0] - 1234.0 / 32768.0).abs() < 1e-4);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn finds_data_chunk_after_extra_chunk() {
        let path = tmp("list");
        let mut bytes = header(1, 16000, Some(&[7u8; 26]));
        for v in [100i16, -100, 200] {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        std::fs::write(&path, &bytes).unwrap();
        let got = WavTail::new(path.clone()).read_new().unwrap();
        assert_eq!(got.len(), 3);
        assert!((got[1] + 100.0 / 32768.0).abs() < 1e-4);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn stereo_48k_is_mixed_and_resampled() {
        let path = tmp("stereo");
        let mut w = hound::WavWriter::create(&path, spec(2, 48000)).unwrap();
        for _ in 0..4800 {
            w.write_sample(1000i16).unwrap();
            w.write_sample(3000i16).unwrap();
        }
        w.flush().unwrap();
        let got = WavTail::new(path.clone()).read_new().unwrap();
        assert!((got.len() as i64 - 1600).abs() <= 1, "len {}", got.len());
        assert!((got[10] - 2000.0 / 32768.0).abs() < 1e-3);
        w.finalize().unwrap();
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn resample_16k_is_identity() {
        let s = vec![0.1, 0.2, 0.3];
        assert_eq!(resample_to_16k(&s, 16000), s);
    }

    #[test]
    fn resample_48k_len() {
        let s = vec![0.5f32; 48000];
        let out = resample_to_16k(&s, 48000);
        assert!((out.len() as i64 - 16000).abs() <= 1);
        assert!(out.iter().all(|v| (v - 0.5).abs() < 1e-6));
    }
}
