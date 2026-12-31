//! Odsłuch otwartego nagrania od wybranego miejsca. Dźwięk jest ten sam, który czyta transkrypcja: 16 kHz, mono.
//! Położenie liczy okno programu, tu jest tylko start i stop.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use tauri::State;

use crate::audio::decode::{decode_to_16k_mono, TARGET_SAMPLE_RATE};

type Samples = Arc<Vec<i16>>;

#[derive(Default)]
pub struct PlaybackState {
    /// shortcut: całe nagranie w pamięci (ok. 115 MB na godzinę), czytać z dysku, gdy to przeszkodzi przy 8 GB RAM.
    loaded: Mutex<Option<(PathBuf, Samples)>>,
    /// Otwarte nagranie: tylko jego dźwięk zostaje w pamięci.
    wanted: Mutex<Option<PathBuf>>,
    /// Jedno wczytywanie naraz: kilka kliknięć w długim nagraniu nie dekoduje go kilka razy.
    loading: tokio::sync::Mutex<()>,
    output: Mutex<Option<output::Output>>,
    /// Rośnie przy każdym starcie i stopie: wczytywanie, które się spóźniło, niczego już nie włączy.
    run: AtomicU64,
}

fn from_ms(samples: &[i16], ms: u64) -> usize {
    (ms.saturating_mul(u64::from(TARGET_SAMPLE_RATE)) / 1000).min(samples.len() as u64) as usize
}

fn load(path: &Path) -> Result<Samples, String> {
    let audio = decode_to_16k_mono(path).map_err(|e| e.to_string())?;
    Ok(Arc::new(audio.into_iter().map(|s| (s.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16).collect()))
}

/// Gra od `ms` i zwraca długość nagrania. `None`: w trakcie wczytywania przyszło nowsze polecenie.
#[tauri::command]
pub async fn playback_play(path: String, ms: u64, state: State<'_, PlaybackState>) -> Result<Option<u64>, String> {
    let run = state.run.fetch_add(1, Ordering::SeqCst) + 1;
    state.output.lock().unwrap().take();
    let path = PathBuf::from(path);
    *state.wanted.lock().unwrap() = Some(path.clone());
    let _one = state.loading.lock().await;
    if state.run.load(Ordering::SeqCst) != run {
        return Ok(None);
    }
    let cached = state.loaded.lock().unwrap().as_ref().filter(|(p, _)| *p == path).map(|(_, s)| s.clone());
    let samples = match cached {
        Some(samples) => samples,
        None => {
            state.loaded.lock().unwrap().take();
            let file = path.clone();
            let samples = tauri::async_runtime::spawn_blocking(move || load(&file)).await.map_err(|e| e.to_string())??;
            let wanted = state.wanted.lock().unwrap();
            if wanted.as_ref() == Some(&path) {
                *state.loaded.lock().unwrap() = Some((path, samples.clone()));
            }
            samples
        }
    };
    let mut output = state.output.lock().unwrap();
    if state.run.load(Ordering::SeqCst) != run {
        return Ok(None);
    }
    let duration = samples.len() as u64 * 1000 / u64::from(TARGET_SAMPLE_RATE);
    let start = from_ms(&samples, ms);
    *output = Some(output::start(samples, start)?);
    Ok(Some(duration))
}

/// `release`: nagranie zamknięte, można zwolnić pamięć.
#[tauri::command]
pub fn playback_stop(release: bool, state: State<PlaybackState>) {
    let mut output = state.output.lock().unwrap();
    state.run.fetch_add(1, Ordering::SeqCst);
    output.take();
    if release {
        let mut wanted = state.wanted.lock().unwrap();
        wanted.take();
        state.loaded.lock().unwrap().take();
    }
}

/// `pacat` jest w tym samym pakiecie co `pactl`, którego używa nagrywanie. Koniec programu zamyka mu wejście, więc milknie sam.
#[cfg(target_os = "linux")]
mod output {
    use super::{Samples, TARGET_SAMPLE_RATE};
    use std::io::Write;
    use std::process::{Child, Command, Stdio};

    pub struct Output(Child);

    impl Drop for Output {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    pub fn start(samples: Samples, start: usize) -> Result<Output, String> {
        let mut child = Command::new("pacat")
            .args(["--playback", "--raw", "--format=s16le", "--channels=1", "--latency-msec=60"])
            .arg(format!("--rate={TARGET_SAMPLE_RATE}"))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("pacat: {e}"))?;
        let mut pipe = child.stdin.take().ok_or("pacat: brak wejścia")?;
        std::thread::spawn(move || {
            for chunk in samples[start..].chunks(4096) {
                let bytes: Vec<u8> = chunk.iter().flat_map(|s| s.to_le_bytes()).collect();
                // Błąd zapisu to zatrzymany odsłuch.
                if pipe.write_all(&bytes).is_err() {
                    return;
                }
            }
        });
        Ok(Output(child))
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod output {
    use super::{Samples, TARGET_SAMPLE_RATE};
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use std::sync::mpsc;
    use std::time::Duration;

    /// Strumień cpal żyje w osobnym wątku (nie musi być Send); zamknięcie kanału go kończy.
    pub struct Output {
        _stop: mpsc::Sender<()>,
    }

    fn open(samples: Samples, start: usize) -> Result<cpal::Stream, String> {
        let device = cpal::default_host().default_output_device().ok_or("Brak urządzenia do odtwarzania dźwięku")?;
        let config = device.default_output_config().map_err(|e| e.to_string())?;
        let channels = usize::from(config.channels()).max(1);
        let step = f64::from(TARGET_SAMPLE_RATE) / f64::from(config.sample_rate());
        let mut at = start as f64;
        let stream = device
            .build_output_stream::<f32, _, _>(
                config.config(),
                move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    for frame in out.chunks_mut(channels) {
                        let i = at as usize;
                        let sample = |i: usize| samples.get(i).map_or(0.0, |s| f32::from(*s) / f32::from(i16::MAX));
                        let value = sample(i) + (sample(i + 1) - sample(i)) * at.fract() as f32;
                        frame.fill(value);
                        at += step;
                    }
                },
                |e: cpal::Error| eprintln!("[playback] {e}"),
                Some(Duration::from_secs(5)),
            )
            .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(stream)
    }

    pub fn start(samples: Samples, start: usize) -> Result<Output, String> {
        let (stop, stopped) = mpsc::channel::<()>();
        let (ready, result) = mpsc::channel();
        std::thread::spawn(move || match open(samples, start) {
            Ok(_stream) => {
                let _ = ready.send(Ok(()));
                let _ = stopped.recv();
            }
            Err(e) => drop(ready.send(Err(e))),
        });
        result.recv().map_err(|e| e.to_string())??;
        Ok(Output { _stop: stop })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_never_passes_the_end() {
        let samples = vec![0i16; 16_000];
        assert_eq!(from_ms(&samples, 0), 0);
        assert_eq!(from_ms(&samples, 500), 8_000);
        assert_eq!(from_ms(&samples, 5_000), 16_000);
        assert_eq!(from_ms(&samples, u64::MAX), 16_000);
    }

    #[test]
    fn loads_the_recording_at_16_khz() {
        let samples = load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/glosowka.ogg")).unwrap();
        assert!((31_000..35_000).contains(&samples.len()), "{}", samples.len());
        assert!(samples.iter().any(|s| s.abs() > 1000));
    }
}
