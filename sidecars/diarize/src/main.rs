//! Sidecar SiloWhisper z sherpa-onnx: rozpoznawanie mówców (opis niżej) i transkrypcja modelem Parakeet (`--asr`, zob. asr.rs).
//! Nazwa programu została z czasów, gdy robił tylko to pierwsze.
//!
//! Użycie: ai-transkrypt-diarize --seg MODEL --emb MODEL --input PLIK [--speakers N] [--threshold T]
//! PLIK: surowe próbki f32 little-endian, 16 kHz mono.
//! Wyjście (stdout, wiersz po wierszu):
//!   `P <procent>`           postęp 0–100
//!   `T <start_ms> <end_ms> <mówca>`  wypowiedź (po kolei od początku nagrania)
//!   `DONE <liczba mówców>`  koniec
//! Błąd: komunikat na stderr i kod wyjścia 1.
//!
//! Osobny proces, bo gotowe biblioteki sherpa-onnx (onnxruntime) zbudowane starszym kompilatorem C++
//! w jednym pliku z whisper.cpp kończą się `free(): invalid pointer` (różne kopie std::regex).
//! Przy okazji: proces da się przerwać (sherpa-onnx sam nie pozwala przerwać obliczeń).

mod asr;

use sherpa_onnx::{OfflineSpeakerDiarization, OfflineSpeakerDiarizationConfig};
use std::io::Write;

struct Args {
    seg: String,
    emb: String,
    input: String,
    speakers: Option<i32>,
    threshold: f32,
}

fn parse_args() -> Result<Args, String> {
    let mut seg = None;
    let mut emb = None;
    let mut input = None;
    let mut speakers = None;
    let mut threshold = 0.5f32;
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        let mut val = || it.next().ok_or_else(|| format!("brak wartości po {a}"));
        match a.as_str() {
            "--seg" => seg = Some(val()?),
            "--emb" => emb = Some(val()?),
            "--input" => input = Some(val()?),
            "--speakers" => {
                let n: i32 = val()?.parse().map_err(|_| "--speakers: oczekiwano liczby".to_string())?;
                if n > 0 {
                    speakers = Some(n);
                }
            }
            "--threshold" => {
                threshold = val()?.parse().map_err(|_| "--threshold: oczekiwano liczby".to_string())?
            }
            other => return Err(format!("nieznany argument: {other}")),
        }
    }
    Ok(Args {
        seg: seg.ok_or("brak --seg")?,
        emb: emb.ok_or("brak --emb")?,
        input: input.ok_or("brak --input")?,
        speakers,
        threshold,
    })
}

/// Surowe próbki f32 little-endian z pliku.
fn read_samples(path: &str) -> Result<Vec<f32>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("nie można odczytać {path}: {e}"))?;
    if bytes.len() % 4 != 0 {
        return Err("plik próbek ma długość niepodzielną przez 4".into());
    }
    Ok(bytes.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
}

fn threads() -> i32 {
    performance_cores()
        .or_else(|| std::thread::available_parallelism().ok().map(|n| n.get()))
        .map_or(4, |n| n.min(8) as i32)
}

/// Liczba szybkich rdzeni na układach Apple. Z wolnymi rdzeniami jest gorzej, bo szybkie na nie czekają
/// (M1, Parakeet, 60 s nagrania: 4 wątki 8,7 s, 8 wątków 11,5 s). `None`: Mac z Intelem.
#[cfg(target_os = "macos")]
fn performance_cores() -> Option<usize> {
    let out = std::process::Command::new("/usr/sbin/sysctl").args(["-n", "hw.perflevel0.physicalcpu"]).output().ok()?;
    String::from_utf8(out.stdout).ok()?.trim().parse().ok().filter(|n| *n > 0)
}

#[cfg(not(target_os = "macos"))]
fn performance_cores() -> Option<usize> {
    None
}

fn run() -> Result<(), String> {
    let args = parse_args()?;
    let samples = read_samples(&args.input)?;
    let threads = threads();
    let mut config = OfflineSpeakerDiarizationConfig::default();
    config.segmentation.pyannote.model = Some(args.seg);
    config.segmentation.num_threads = threads;
    config.embedding.model = Some(args.emb);
    config.embedding.num_threads = threads;
    config.clustering.num_clusters = args.speakers.unwrap_or(-1);
    config.clustering.threshold = args.threshold;

    let engine = OfflineSpeakerDiarization::create(&config)
        .ok_or("nie można wczytać modeli rozpoznawania mówców")?;
    let out = std::io::stdout();
    let mut last = -1i64;
    let result = engine
        .process_with_callback(&samples, |done, total| {
            if total > 0 {
                let p = (done.max(0) as i64 * 100 / total as i64).clamp(0, 100);
                if p != last {
                    last = p;
                    let mut o = out.lock();
                    let _ = writeln!(o, "P {p}");
                    let _ = o.flush();
                }
            }
        })
        .ok_or("rozpoznawanie mówców nie powiodło się")?;

    let mut o = out.lock();
    for s in result.sort_by_start_time() {
        if s.end > s.start && s.speaker >= 0 {
            let a = (s.start.max(0.0) * 1000.0) as u64;
            let b = (s.end.max(0.0) * 1000.0) as u64;
            writeln!(o, "T {a} {b} {}", s.speaker).map_err(|e| e.to_string())?;
        }
    }
    writeln!(o, "DONE {}", result.num_speakers()).map_err(|e| e.to_string())?;
    o.flush().map_err(|e| e.to_string())
}

fn main() {
    let mut args = std::env::args().skip(1).peekable();
    let result = if args.next_if(|a| a == "--asr").is_some() { asr::run(args) } else { run() };
    if let Err(e) = result {
        eprintln!("ai-transkrypt-diarize: {e}");
        std::process::exit(1);
    }
}
