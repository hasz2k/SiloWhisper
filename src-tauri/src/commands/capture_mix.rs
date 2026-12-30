//! Wspólne dla wszystkich systemów: miksowanie nagrania mikrofonu z dźwiękiem systemowym
//! i nadawanie nagraniom niepowtarzalnych nazw.

use std::path::{Path, PathBuf};

/// Częstotliwość nagrań (Whisper i tak pracuje na 16 kHz mono).
pub const RATE: u32 = 16_000;

/// Miesza dwa nagrania 16 kHz mono wyrównane do końca: oba kończą się w chwili zatrzymania,
/// a mikrofon Bluetooth startuje później (przełączanie profilu). Krótsze nagranie dostaje ciszę na początku.
/// Próbki są sumowane i obcinane do zakresu i16.
pub fn mix_end_aligned(a: &[i16], b: &[i16]) -> Vec<i16> {
    let n = a.len().max(b.len());
    let (oa, ob) = (n - a.len(), n - b.len());
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let x = if i >= oa { a[i - oa] as i32 } else { 0 };
        let y = if i >= ob { b[i - ob] as i32 } else { 0 };
        out.push((x + y).clamp(i16::MIN as i32, i16::MAX as i32) as i16);
    }
    out
}

/// Dokłada ciszę na początku, żeby ścieżka miała `len` próbek (wyrównanie do końca, jak w `mix_end_aligned`).
fn pad_start(x: &[i16], len: usize) -> Vec<i16> {
    let mut out = vec![0; len.saturating_sub(x.len())];
    out.extend_from_slice(x);
    out
}

/// Osobne ścieżki nagrania mieszanego: (mikrofon, dźwięk systemowy), obok pliku nagrania.
/// Whisper z miksu zapisuje tylko jeden z dwóch głosów naraz, dlatego transkrypcja bierze je osobno.
/// Rozszerzenie inne niż audio: dodanie całego folderu do kolejki ich nie dubluje. W środku zwykły WAV.
pub fn track_paths(recording: &Path) -> (PathBuf, PathBuf) {
    (recording.with_extension("mic.track"), recording.with_extension("system.track"))
}

/// Usuwa osobne ścieżki nagrania, jeśli są.
pub fn remove_tracks(recording: &Path) {
    let (mic, sys) = track_paths(recording);
    let _ = std::fs::remove_file(mic);
    let _ = std::fs::remove_file(sys);
}

/// Czyta osobne ścieżki nagrania (16 kHz mono, ta sama oś czasu co nagranie). `None`, gdy to zwykły plik
/// albo którejś ścieżki nie da się odczytać: wtedy transkrypcja idzie z samego nagrania.
pub fn read_tracks(recording: &Path) -> Option<(Vec<f32>, Vec<f32>)> {
    let (mic, sys) = track_paths(recording);
    if !mic.exists() || !sys.exists() {
        return None;
    }
    let to_f32 = |x: Vec<i16>| x.into_iter().map(|v| v as f32 / 32768.0).collect();
    match (read_samples(&mic), read_samples(&sys)) {
        (Ok(m), Ok(s)) => Some((to_f32(m), to_f32(s))),
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("[mix] osobne ścieżki pominięte: {e}");
            None
        }
    }
}

/// Docelowa głośność (RMS) każdej ścieżki przed zmiksowaniem i największe wzmocnienie.
/// Cichy mikrofon Bluetooth nie ginie wtedy pod głośnym filmem.
pub const TARGET_RMS: f64 = 3000.0;
pub const MAX_GAIN: f64 = 8.0;
/// Ścieżka cichsza niż to (RMS) to sam szum albo cisza: nie wzmacniamy jej, żeby nie dodać syku.
pub const NOISE_FLOOR_RMS: f64 = 150.0;

/// RMS z próbek różnych od zera (0, gdy brak takich próbek).
fn track_rms(x: &[i16]) -> f64 {
    let nz = x.iter().filter(|&&v| v != 0).count();
    if nz == 0 {
        return 0.0;
    }
    (x.iter().map(|&v| (v as f64).powi(2)).sum::<f64>() / nz as f64).sqrt()
}

/// Najwyższe wzmocnienie dla ścieżki: pełne dla mowy, żadne (1.0) dla szumu.
fn max_gain_for(x: &[i16]) -> f64 {
    if track_rms(x) < NOISE_FLOOR_RMS {
        1.0
    } else {
        MAX_GAIN
    }
}

/// Wyrównuje głośność ścieżki do `target_rms`: liczy RMS z próbek różnych od zera
/// (cisza i dopełnienie zerami się nie liczą), wzmocnienie = target_rms / rms, najwyżej `max_gain`,
/// może też ściszać. Wynik obcięty do zakresu i16. Pusta albo cała zerowa ścieżka wraca bez zmian.
pub fn normalize_gain(samples: &[i16], target_rms: f64, max_gain: f64) -> Vec<i16> {
    if samples.is_empty() {
        return Vec::new();
    }
    let nz_count = samples.iter().filter(|&&x| x != 0).count();
    if nz_count == 0 {
        return samples.to_vec();
    }
    let rms: f64 = (
        samples
            .iter()
            .filter(|&&x| x != 0)
            .map(|&x| x as f64)
            .map(|x| x * x)
            .sum::<f64>()
            / nz_count as f64
    ).sqrt();
    let gain = (target_rms / rms).min(max_gain);
    samples
        .iter()
        .map(|&x| {
            if x == 0 {
                0
            } else {
                ((x as f64) * gain).round() as i16
            }
        })
        .collect()
}

/// Nazwa pliku nagrania bez rozszerzenia, bezpieczna dla systemu plików: zostają litery, cyfry, '-' i '_',
/// inne znaki zamieniane na '_', najwyżej 64 znaki. Pusty wynik daje "nagranie".
pub fn sanitize_stem(stem: &str) -> String {
    let mut out = String::with_capacity(64);
    for c in stem.chars() {
        if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
            out.push(c);
        } else {
            out.push('_');
        }
    }
    out.truncate(64);
    if out.is_empty() {
        return "nagranie".to_string();
    }
    out
}

/// Czyta nagranie jako 16 kHz mono. Inne formaty przelicza dekoder aplikacji
/// (mikrofon na macOS nagrywa z częstotliwością urządzenia, zwykle 44,1 albo 48 kHz).
fn read_samples(path: &Path) -> Result<Vec<i16>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let mut reader = hound::WavReader::open(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    let spec = reader.spec();
    if spec.channels != 1 || spec.sample_rate != RATE || spec.bits_per_sample != 16 {
        if reader.len() == 0 {
            return Ok(Vec::new());
        }
        let samples = crate::audio::decode::decode_to_16k_mono(path).map_err(|e| format!("{}: {e}", path.display()))?;
        return Ok(samples.into_iter().map(|v| (v.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).collect());
    }
    // Nagranie przerwane w trakcie zapisu może mieć uciętą ostatnią próbkę: bierzemy tyle, ile się da.
    Ok(reader.samples::<i16>().map_while(Result::ok).collect())
}

fn write_wav(path: &Path, samples: &[i16]) -> Result<(), String> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).map_err(|e| format!("{}: {}", path.display(), e))?;
    for &s in samples {
        w.write_sample(s).map_err(|e| e.to_string())?;
    }
    w.finalize().map_err(|e| e.to_string())
}

/// Miesza mikrofon (`a`) i dźwięk systemowy (`b`) do `out` (16 kHz mono), a obok zapisuje obie ścieżki
/// osobno (`track_paths`), tej samej długości co miks. Brakujący plik traktuje jak ciszę;
/// błąd tylko wtedy, gdy oba są puste.
pub fn mix_wav_files(a: &Path, b: &Path, out: &Path) -> Result<(), String> {
    let sa = read_samples(a)?;
    let sb = read_samples(b)?;
    if sa.is_empty() && sb.is_empty() {
        return Err("Nagranie jest puste: ani mikrofon, ani dźwięk systemowy nic nie nagrały".to_string());
    }
    // Diagnostyka w logu: która ścieżka coś nagrała i jak głośno.
    let stats = |name: &str, x: &[i16]| {
        eprintln!(
            "[mix] {name}: {:.1} s, rms {:.0}, peak {}",
            x.len() as f64 / RATE as f64,
            track_rms(x),
            x.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0)
        );
    };
    stats(&a.display().to_string(), &sa);
    stats(&b.display().to_string(), &sb);
    let sa = normalize_gain(&sa, TARGET_RMS, max_gain_for(&sa));
    let sb = normalize_gain(&sb, TARGET_RMS, max_gain_for(&sb));
    let mixed = mix_end_aligned(&sa, &sb);
    write_wav(out, &mixed)?;
    // Bez osobnych ścieżek nagranie nadal jest dobre: transkrypcja pójdzie wtedy z miksu.
    let (mic, sys) = track_paths(out);
    let tracks = write_wav(&mic, &pad_start(&sa, mixed.len())).and_then(|()| write_wav(&sys, &pad_start(&sb, mixed.len())));
    if let Err(e) = tracks {
        eprintln!("[mix] nie zapisano osobnych ścieżek: {e}");
        remove_tracks(out);
    }
    Ok(())
}

fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::rename(from, to)
        .or_else(|_| std::fs::copy(from, to).map(|_| ()).and_then(|()| std::fs::remove_file(from)))
}

/// Wolna nazwa `<base>.<ext>` w katalogu; dopisuje -2, -3…, gdy plik już jest.
pub fn free_path(dir: &Path, base: &str, ext: &str) -> PathBuf {
    let mut target = dir.join(format!("{base}.{ext}"));
    let mut n = 2;
    while target.exists() {
        target = dir.join(format!("{base}-{n}.{ext}"));
        n += 1;
    }
    target
}

/// Przenosi gotowe nagranie (z osobnymi ścieżkami, jeśli są) pod niepowtarzalną nazwę `<stem>.wav` w tym samym katalogu
/// (dopisuje -2, -3…, gdy plik już jest). Zwraca nową ścieżkę.
pub fn rename_recording(path: &Path, stem: &str) -> Result<PathBuf, String> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let target = free_path(dir, &sanitize_stem(stem), "wav");
    move_file(path, &target).map_err(|e| {
        format!(
            "Nie można zapisać nagrania jako {}: {}. Nagranie zostało w {}",
            target.display(),
            e,
            path.display()
        )
    })?;
    // Osobne ścieżki idą za nagraniem. Niepełny komplet nic nie daje, więc wtedy usuwamy obie.
    let (from, to) = (track_paths(path), track_paths(&target));
    if from.0.exists() && from.1.exists() {
        if let Err(e) = move_file(&from.0, &to.0).and_then(|()| move_file(&from.1, &to.1)) {
            eprintln!("[mix] nie przeniesiono osobnych ścieżek: {e}");
            remove_tracks(&target);
            remove_tracks(path);
        }
    }
    Ok(target)
}

/// Nagranie, którego nikt nie zatrzymał (awaria, brak prądu), dostaje własną nazwę, zanim następne zajmie jego plik.
/// `None`, gdy pliku nie ma albo nie ma w nim dźwięku. Błąd, gdy nie da się go przenieść: nowe nagranie by je skasowało.
pub fn rescue_interrupted(recording: &Path) -> Result<Option<PathBuf>, String> {
    let Ok(meta) = std::fs::metadata(recording) else { return Ok(None) };
    let header = read_header(recording);
    if meta.len() == 0 || header == Some(meta.len()) {
        return Ok(None);
    }
    let saved = rename_recording(recording, "przerwane-nagranie")?;
    if let Some(data_start) = header {
        if let Err(e) = fix_wav_sizes(&saved, data_start, meta.len()) {
            eprintln!("[capture] nie naprawiono nagłówka {}: {e}", saved.display());
        }
    }
    Ok(Some(saved))
}

/// Pozycja pierwszego bajtu dźwięku; `None`, gdy nagłówek jest niepełny.
fn read_header(path: &Path) -> Option<u64> {
    use std::io::Read;
    let mut head = Vec::new();
    std::fs::File::open(path).ok()?.take(64 * 1024).read_to_end(&mut head).ok()?;
    super::live::wav_tail::parse_header(&head).map(|(_, data_start)| data_start)
}

/// Długości w nagłówku WAV zapisuje dopiero zatrzymanie nagrywania; bez nich plik wygląda na pusty.
fn fix_wav_sizes(path: &Path, data_start: u64, len: u64) -> std::io::Result<()> {
    use std::io::{Seek, SeekFrom, Write};
    let size = |n: u64| u32::try_from(n).unwrap_or(u32::MAX).to_le_bytes();
    let mut file = std::fs::OpenOptions::new().write(true).open(path)?;
    file.seek(SeekFrom::Start(4))?;
    file.write_all(&size(len - 8))?;
    file.seek(SeekFrom::Start(data_start - 4))?;
    file.write_all(&size(len - data_start))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mix_pads_shorter_at_start() {
        assert_eq!(mix_end_aligned(&[1, 2, 3, 4], &[10, 20]), vec![1, 2, 13, 24]);
        assert_eq!(mix_end_aligned(&[10, 20], &[1, 2, 3, 4]), vec![1, 2, 13, 24]);
    }

    #[test]
    fn mix_clamps() {
        assert_eq!(mix_end_aligned(&[30000, -30000], &[10000, -10000]), vec![i16::MAX, i16::MIN]);
    }

    #[test]
    fn mix_empty() {
        assert_eq!(mix_end_aligned(&[], &[]), Vec::<i16>::new());
        assert_eq!(mix_end_aligned(&[5], &[]), vec![5]);
    }

    fn rms(s: &[i16]) -> f64 {
        let nz: Vec<f64> = s.iter().filter(|&&x| x != 0).map(|&x| x as f64).collect();
        (nz.iter().map(|x| x * x).sum::<f64>() / nz.len() as f64).sqrt()
    }

    #[test]
    fn gain_quiet_track_is_boosted_to_target() {
        let quiet: Vec<i16> = (0..1000).map(|i| if i % 2 == 0 { 500 } else { -500 }).collect();
        let out = normalize_gain(&quiet, 3000.0, 8.0);
        assert_eq!(out.len(), quiet.len());
        assert!((rms(&out) - 3000.0).abs() < 5.0, "rms {}", rms(&out));
    }

    #[test]
    fn gain_is_capped_and_loud_track_is_lowered() {
        let tiny = vec![100i16, -100, 100, -100];
        assert_eq!(normalize_gain(&tiny, 3000.0, 8.0), vec![800, -800, 800, -800]);
        let loud = vec![12000i16, -12000];
        assert_eq!(normalize_gain(&loud, 3000.0, 8.0), vec![3000, -3000]);
    }

    #[test]
    fn gain_ignores_zero_padding_and_clamps() {
        // Zera (dopełnienie) nie zaniżają RMS: liczy się tylko 1000 i -1000.
        assert_eq!(normalize_gain(&[0, 0, 1000, -1000], 3000.0, 8.0), vec![0, 0, 3000, -3000]);
        assert_eq!(normalize_gain(&[], 3000.0, 8.0), Vec::<i16>::new());
        assert_eq!(normalize_gain(&[0, 0], 3000.0, 8.0), vec![0, 0]);
        // Pojedynczy szczyt w cichej ścieżce: wzmocnienie 8 nie może przekroczyć i16.
        // RMS ≈ 316, wzmocnienie obcięte do 8, szczyt 6000 * 8 = 48000 -> i16::MAX.
        let mut peaky = vec![100i16; 399];
        peaky.push(6000);
        let out = normalize_gain(&peaky, 3000.0, 8.0);
        assert_eq!(out[0], 800);
        assert_eq!(out[399], i16::MAX);
    }

    #[test]
    fn noise_is_not_boosted_speech_is() {
        assert_eq!(max_gain_for(&[48, -48, 30]), 1.0);
        assert_eq!(max_gain_for(&[700, -700]), MAX_GAIN);
        assert_eq!(max_gain_for(&[]), 1.0);
    }

    #[test]
    fn stem_is_sanitized() {
        assert_eq!(sanitize_stem("nagranie-2026-12-11_12-30-05"), "nagranie-2026-12-11_12-30-05");
        assert_eq!(sanitize_stem("../a b/c"), "___a_b_c");
        assert_eq!(sanitize_stem(""), "nagranie");
        assert_eq!(sanitize_stem(&"x".repeat(100)).len(), 64);
        assert_eq!(sanitize_stem("łódź"), "__d_");
    }

    #[test]
    fn microphone_at_48_khz_is_resampled_before_mixing() {
        let dir = std::env::temp_dir().join(format!("silowhisper-mix48-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (mic, sys, out) = (dir.join("mic.wav"), dir.join("sys.wav"), dir.join("out.wav"));
        // Mikrofon 48 kHz: 1 s ciszy, potem 1 s tonu 440 Hz. Dźwięk systemowy 16 kHz: 2 s ciszy.
        let spec = |rate| hound::WavSpec { channels: 1, sample_rate: rate, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(&mic, spec(48_000)).unwrap();
        for i in 0..96_000u32 {
            let v = if i < 48_000 { 0.0 } else { (i as f64 * 440.0 * std::f64::consts::TAU / 48_000.0).sin() * 4000.0 };
            w.write_sample(v as i16).unwrap();
        }
        w.finalize().unwrap();
        let mut w = hound::WavWriter::create(&sys, spec(RATE)).unwrap();
        for _ in 0..32_000 { w.write_sample(0i16).unwrap(); }
        w.finalize().unwrap();

        mix_wav_files(&mic, &sys, &out).unwrap();
        let mixed = read_samples(&out).unwrap();
        assert!((31_500..=32_500).contains(&mixed.len()), "{} próbek", mixed.len());
        // Ton zaczyna się w 1. sekundzie, ma właściwą wysokość (440 okresów) i słyszalną głośność.
        assert!(track_rms(&mixed[..14_000]) < 50.0);
        let tone = &mixed[17_000..31_000];
        assert!(track_rms(tone) > 1000.0, "rms {}", track_rms(tone));
        let rising = tone.windows(2).filter(|p| p[0] < 0 && p[1] >= 0).count();
        assert!((380..=390).contains(&rising), "{rising} okresów w 0,875 s");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn wav_files_mix_and_rename() {
        let dir = std::env::temp_dir().join(format!("silowhisper-mix-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let spec = hound::WavSpec { channels: 1, sample_rate: RATE, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(dir.join("a.wav"), spec).unwrap();
        for s in [1i16, 2, 3] {
            w.write_sample(s).unwrap();
        }
        w.finalize().unwrap();
        let out = dir.join("out.wav");
        mix_wav_files(&dir.join("a.wav"), &dir.join("missing.wav"), &out).unwrap();
        let got: Vec<i16> = hound::WavReader::open(&out).unwrap().samples::<i16>().map(|s| s.unwrap()).collect();
        // Ścieżka poniżej progu szumu (RMS ≈ 2) nie jest wzmacniana; brakująca jest ciszą.
        assert_eq!(got, vec![1, 2, 3]);
        assert!(mix_wav_files(&dir.join("x.wav"), &dir.join("y.wav"), &out).is_err());

        let first = rename_recording(&out, "rec").unwrap();
        assert_eq!(first, dir.join("rec.wav"));
        std::fs::copy(&first, &out).unwrap();
        assert_eq!(rename_recording(&out, "rec").unwrap(), dir.join("rec-2.wav"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn separate_tracks_share_the_time_axis_and_follow_the_recording() {
        let dir = std::env::temp_dir().join(format!("silowhisper-tracks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (mic, sys, out) = (dir.join("m.wav"), dir.join("s.wav"), dir.join("out.wav"));
        write_wav(&mic, &[7, -7]).unwrap();
        write_wav(&sys, &[1, 2, 3, 4]).unwrap();
        mix_wav_files(&mic, &sys, &out).unwrap();

        // Krótszy mikrofon dostaje ciszę na początku, tak samo jak w miksie.
        let rec = rename_recording(&out, "rec").unwrap();
        assert!(read_tracks(&out).is_none(), "ścieżki nie mogą zostać przy starej nazwie");
        let (m, s) = read_tracks(&rec).unwrap();
        let back = |x: Vec<f32>| x.into_iter().map(|v| (v * 32768.0).round() as i16).collect::<Vec<_>>();
        assert_eq!(back(m), vec![0, 0, 7, -7]);
        assert_eq!(back(s), vec![1, 2, 3, 4]);

        // Niepełny komplet: transkrypcja ma iść z samego nagrania.
        std::fs::remove_file(track_paths(&rec).0).unwrap();
        assert!(read_tracks(&rec).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn interrupted_recording_is_kept_and_readable() {
        let dir = std::env::temp_dir().join(format!("silowhisper-rescue-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let rec = dir.join("rec.wav");
        assert_eq!(rescue_interrupted(&rec), Ok(None));

        // Sam nagłówek, bez dźwięku: nie ma czego ratować.
        write_wav(&rec, &[]).unwrap();
        assert_eq!(rescue_interrupted(&rec), Ok(None));

        // Po zabitym pw-record obie długości w nagłówku są niezapisane.
        for name in ["przerwane-nagranie.wav", "przerwane-nagranie-2.wav"] {
            write_wav(&rec, &[5, -6, 7]).unwrap();
            let mut bytes = std::fs::read(&rec).unwrap();
            let data = read_header(&rec).unwrap() as usize;
            bytes[4..8].copy_from_slice(&8u32.to_le_bytes());
            bytes[data - 4..data].copy_from_slice(&0u32.to_le_bytes());
            std::fs::write(&rec, &bytes).unwrap();

            assert_eq!(rescue_interrupted(&rec), Ok(Some(dir.join(name))));
            assert!(!rec.exists());
            assert_eq!(read_samples(&dir.join(name)).unwrap(), vec![5, -6, 7]);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
