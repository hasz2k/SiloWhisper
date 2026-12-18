//! Nagrywanie na macOS.
//! Dźwięk systemowy: ScreenCaptureKit (macOS 13+).
//! Mikrofon: CoreAudio przez cpal. Plik WAV ma jeden kanał i częstotliwość urządzenia;
//! dekoder przy transkrypcji przelicza na 16 kHz.
use super::AudioSource;
use crate::commands::capture_mix::mix_wav_files;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Data, SampleFormat};
use screencapturekit::prelude::*;
use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;
use tauri::State;

pub const SUPPORTED: bool = true;

type SharedWriter = Arc<Mutex<Option<hound::WavWriter<BufWriter<File>>>>>;

/// Jedno trwające nagranie do jednego pliku WAV.
enum Recording {
    /// Dźwięk systemowy przez ScreenCaptureKit.
    System { stream: SCStream, writer: SharedWriter },
    /// Mikrofon przez cpal. Strumień żyje w osobnym wątku, który kończy go na sygnał stopu.
    Mic {
        stop_tx: mpsc::Sender<()>,
        handle: JoinHandle<()>,
        writer: SharedWriter,
    },
}

impl Recording {
    fn writer(&self) -> &SharedWriter {
        match self {
            Recording::System { writer, .. } | Recording::Mic { writer, .. } => writer,
        }
    }

    /// Zatrzymuje strumień i zamyka plik (jeśli nie został zamknięty wcześniej).
    fn finish(self) -> Result<(), String> {
        match self {
            Recording::System { stream, writer } => {
                let _ = stream.stop_capture();
                close_wav(&writer)
            }
            Recording::Mic { stop_tx, handle, writer } => {
                let _ = stop_tx.send(());
                let joined = handle.join();
                close_wav(&writer)?;
                joined.map_err(|_| "Wątek nagrywania zakończył się błędem".to_string())
            }
        }
    }
}

enum Session {
    /// Samo źródło systemowe albo sam mikrofon, od razu do `capture_path()`.
    Single(Recording),
    /// Oba źródła naraz, każde do swojego pliku; po zatrzymaniu miksowane do `capture_path()`.
    Mixed {
        mic: Recording,
        system: Recording,
        mic_part: PathBuf,
        sys_part: PathBuf,
    },
}

/// Kończy zapis pliku; późniejsze próbki są ignorowane. Drugie wywołanie nic nie robi.
fn close_wav(writer: &SharedWriter) -> Result<(), String> {
    let wav = writer.lock().map_err(|_| "Błąd blokady pliku WAV".to_string())?.take();
    match wav {
        Some(w) => w.finalize().map_err(|e| format!("Błąd zapisu nagłówka WAV: {}", e)),
        None => Ok(()),
    }
}

#[derive(Default)]
pub struct CaptureState {
    session: Mutex<Option<Session>>,
}

fn capture_path() -> PathBuf {
    std::env::temp_dir().join("ai_transkrypt_capture.wav")
}

struct AudioStreamHandler {
    writer: SharedWriter,
}

impl SCStreamOutputTrait for AudioStreamHandler {
    fn did_output_sample_buffer(
        &self,
        sample_buffer: CMSampleBuffer,
        output_type: SCStreamOutputType,
    ) {
        if !matches!(output_type, SCStreamOutputType::Audio) {
            return;
        }

        if let Ok(audio_buffers) = sample_buffer.audio_buffer_list() {
            if let Ok(mut guard) = self.writer.lock() {
                if let Some(writer) = guard.as_mut() {
                    for buf in &audio_buffers {
                        let bytes = buf.data();
                        for chunk in bytes.chunks_exact(4) {
                            let sample_f32 =
                                f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                            let sample_i16 =
                                (sample_f32.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                            let _ = writer.write_sample(sample_i16);
                        }
                    }
                }
            }
        }
    }
}

fn device_name(device: &cpal::Device) -> String {
    device
        .description()
        .map(|d| d.name().to_string())
        .unwrap_or_else(|_| device.to_string())
}

pub fn list_audio_sources() -> Result<Vec<AudioSource>, String> {
    let mut sources = vec![
        AudioSource {
            id: "default-system".to_string(),
            name: "System Audio (ScreenCaptureKit)".to_string(),
            kind: "system".to_string(),
        },
        AudioSource {
            id: "default-mic".to_string(),
            name: "Default microphone".to_string(),
            kind: "mic".to_string(),
        },
    ];

    if let Ok(devices) = cpal::default_host().input_devices() {
        for device in devices {
            if let Ok(id) = device.id() {
                sources.push(AudioSource {
                    id: id.to_string(),
                    name: device_name(&device),
                    kind: "mic".to_string(),
                });
            }
        }
    }
    Ok(sources)
}

pub fn start_system_capture(
    source_id: Option<String>,
    state: State<CaptureState>,
) -> Result<(), String> {
    let mut session_guard = state.session.lock().unwrap();
    if session_guard.is_some() {
        return Err("Nagrywanie już trwa".to_string());
    }

    let selected = source_id.unwrap_or_else(|| "default-system".to_string());
    let recording = if selected == "default-system" {
        start_screencapture(capture_path())?
    } else {
        start_mic(selected, capture_path())?
    };
    *session_guard = Some(Session::Single(recording));
    Ok(())
}

fn start_screencapture(path: PathBuf) -> Result<Recording, String> {
    let content = SCShareableContent::get().map_err(|e| {
        format!(
            "Brak dostępu do ScreenCaptureKit (sprawdź uprawnienia Nagrywanie ekranu i dźwięku systemowego): {:?}",
            e
        )
    })?;

    let display = content
        .displays()
        .into_iter()
        .next()
        .ok_or_else(|| "Nie znaleziono ekranu do przechwycenia dźwięku".to_string())?;

    let filter = SCContentFilter::create()
        .with_display(&display)
        .with_excluding_windows(&[])
        .build()
        .map_err(|e| format!("Błąd tworzenia filtra ScreenCaptureKit: {:?}", e))?;

    let config = SCStreamConfiguration::new()
        .with_width(2)
        .with_height(2)
        .with_captures_audio(true)
        .with_excludes_current_process_audio(true)
        .with_sample_rate(16000)
        .with_channel_count(1);

    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 16000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };

    let wav_writer = hound::WavWriter::create(&path, spec)
        .map_err(|e| format!("Nie można utworzyć pliku WAV: {}", e))?;
    let shared_writer = Arc::new(Mutex::new(Some(wav_writer)));

    let mut stream = SCStream::new(&filter, &config)
        .map_err(|e| format!("Błąd tworzenia strumienia SCStream: {:?}", e))?;
    stream
        .add_output_handler(
            AudioStreamHandler {
                writer: Arc::clone(&shared_writer),
            },
            SCStreamOutputType::Audio,
        )
        .map_err(|e| format!("Błąd podpinania odbiornika audio: {:?}", e))?;

    stream
        .start_capture()
        .map_err(|e| format!("Nie udało się uruchomić przechwytywania audio: {:?}", e))?;

    Ok(Recording::System { stream, writer: shared_writer })
}

/// Domyślny mikrofon albo urządzenie wejściowe o podanym identyfikatorze cpal.
fn pick_input(selected: &str) -> Result<(cpal::Device, cpal::SupportedStreamConfig), String> {
    let host = cpal::default_host();
    let device = if selected == "default-mic" {
        host.default_input_device()
            .ok_or_else(|| "Nie można znaleźć domyślnego mikrofonu".to_string())?
    } else {
        let id: cpal::DeviceId = selected
            .parse()
            .map_err(|e| format!("Nieprawidłowy identyfikator urządzenia: {}", e))?;
        host.device_by_id(&id)
            .ok_or_else(|| "Wybrany mikrofon jest niedostępny".to_string())?
    };
    let config = device
        .default_input_config()
        .map_err(|e| format!("Nie można odczytać formatu mikrofonu: {}", e))?;
    Ok((device, config))
}

/// Uśrednia kanały do mono i dopisuje próbki do pliku.
fn write_mono<T: Copy>(writer: &SharedWriter, data: &[T], channels: usize, to_f32: impl Fn(T) -> f32) {
    if channels == 0 {
        return;
    }
    if let Ok(mut guard) = writer.lock() {
        if let Some(w) = guard.as_mut() {
            for frame in data.chunks_exact(channels) {
                let sum: f32 = frame.iter().map(|&s| to_f32(s)).sum();
                let sample = (sum / channels as f32).clamp(-1.0, 1.0);
                let _ = w.write_sample((sample * i16::MAX as f32) as i16);
            }
        }
    }
}

fn build_input_stream(
    device: &cpal::Device,
    config: &cpal::SupportedStreamConfig,
    writer: SharedWriter,
) -> Result<cpal::Stream, String> {
    let format = config.sample_format();
    if !matches!(format, SampleFormat::F32 | SampleFormat::I16 | SampleFormat::I32) {
        return Err(format!("Nieobsługiwany format próbek mikrofonu: {:?}", format));
    }
    let channels = config.channels() as usize;

    let data_cb = move |data: &Data, _: &cpal::InputCallbackInfo| match data.sample_format() {
        SampleFormat::F32 => {
            if let Some(s) = data.as_slice::<f32>() {
                write_mono(&writer, s, channels, |v| v);
            }
        }
        SampleFormat::I16 => {
            if let Some(s) = data.as_slice::<i16>() {
                write_mono(&writer, s, channels, |v| v as f32 / i16::MAX as f32);
            }
        }
        SampleFormat::I32 => {
            if let Some(s) = data.as_slice::<i32>() {
                write_mono(&writer, s, channels, |v| v as f32 / i32::MAX as f32);
            }
        }
        _ => {}
    };
    let err_cb = |e: cpal::Error| eprintln!("Błąd strumienia mikrofonu: {}", e);

    device
        .build_input_stream_raw(config.config(), format, data_cb, err_cb, Some(Duration::from_secs(5)))
        .map_err(|e| {
            format!(
                "Nie można otworzyć mikrofonu (sprawdź Ustawienia systemowe → Prywatność i ochrona → Mikrofon): {}",
                e
            )
        })
}

fn start_mic(selected: String, path: PathBuf) -> Result<Recording, String> {
    let (ready_tx, ready_rx) = mpsc::channel::<Result<SharedWriter, String>>();
    let (stop_tx, stop_rx) = mpsc::channel::<()>();

    // Strumień cpal nie musi być Send, więc tworzymy go i kończymy w jednym wątku.
    let handle = std::thread::spawn(move || {
        let setup = (|| {
            let (device, config) = pick_input(&selected)?;
            let spec = hound::WavSpec {
                channels: 1,
                sample_rate: config.sample_rate(),
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            };
            let wav = hound::WavWriter::create(&path, spec)
                .map_err(|e| format!("Nie można utworzyć pliku WAV: {}", e))?;
            let writer: SharedWriter = Arc::new(Mutex::new(Some(wav)));
            let stream = build_input_stream(&device, &config, Arc::clone(&writer))?;
            stream
                .play()
                .map_err(|e| format!("Nie udało się uruchomić nagrywania z mikrofonu: {}", e))?;
            Ok::<_, String>((stream, writer))
        })();

        let stream = match setup {
            Ok((stream, writer)) => {
                let _ = ready_tx.send(Ok(writer));
                stream
            }
            Err(e) => {
                let _ = ready_tx.send(Err(e));
                return;
            }
        };

        // Czekamy na stop (albo na zamknięcie kanału, gdy stan zniknie).
        let _ = stop_rx.recv();
        drop(stream);
    });

    match ready_rx.recv() {
        Ok(Ok(writer)) => Ok(Recording::Mic { stop_tx, handle, writer }),
        Ok(Err(e)) => {
            let _ = handle.join();
            Err(e)
        }
        Err(_) => {
            let _ = handle.join();
            Err("Wątek nagrywania zakończył się nieoczekiwanie".to_string())
        }
    }
}

pub const MIX_SUPPORTED: bool = true;

/// Napisy na żywo czytają pliki nagrania w trakcie zapisu.
pub const LIVE_SUPPORTED: bool = true;

/// Pliki zapisywane teraz przez nagrywanie (dla napisów na żywo); pusto, gdy nic się nie nagrywa.
pub fn live_files(state: &CaptureState) -> Vec<PathBuf> {
    match state.session.lock().unwrap().as_ref() {
        None => Vec::new(),
        Some(Session::Single(_)) => vec![capture_path()],
        Some(Session::Mixed { mic_part, sys_part, .. }) => vec![mic_part.clone(), sys_part.clone()],
    }
}

/// Nagrywa mikrofon i dźwięk systemowy naraz, każde do osobnego pliku; miksuje je `stop_system_capture`.
/// Dźwięk systemowy to zawsze całość z ScreenCaptureKit (na macOS nie wybiera się wyjścia).
pub fn start_mixed_capture(
    _system_id: Option<String>,
    mic_id: String,
    state: &CaptureState,
) -> Result<(), String> {
    let mut session_guard = state.session.lock().unwrap();
    if session_guard.is_some() {
        return Err("Nagrywanie już trwa".to_string());
    }
    if mic_id == "default-system" {
        return Err("Wybierz mikrofon do nagrywania mieszanego".to_string());
    }

    let tmp = std::env::temp_dir();
    // Nazwa z czasem startu: gdy miksowanie się nie uda, następne nagranie nie skasuje surowych plików.
    let id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let mic_part = tmp.join(format!("silowhisper-mix-mic-{id}.wav"));
    let sys_part = tmp.join(format!("silowhisper-mix-sys-{id}.wav"));

    // Najpierw mikrofon: jego otwarcie przełącza słuchawki Bluetooth w tryb zestawu słuchawkowego.
    let mic = start_mic(mic_id, mic_part.clone())?;
    let system = match start_screencapture(sys_part.clone()) {
        Ok(s) => s,
        Err(e) => {
            let _ = mic.finish();
            let _ = std::fs::remove_file(&mic_part);
            let _ = std::fs::remove_file(&sys_part);
            return Err(e);
        }
    };
    *session_guard = Some(Session::Mixed { mic, system, mic_part, sys_part });
    Ok(())
}

pub fn stop_system_capture(state: State<CaptureState>) -> Result<String, String> {
    // Blokada tylko na czas zabrania sesji: miksowanie długiego nagrania jej nie trzyma.
    let session = state
        .session
        .lock()
        .unwrap()
        .take()
        .ok_or_else(|| "Nagrywanie nie jest aktywne".to_string())?;

    let out = capture_path();
    match session {
        Session::Single(recording) => recording.finish()?,
        Session::Mixed { mic, system, mic_part, sys_part } => {
            // Oba pliki zamykamy w tej samej chwili (mikser wyrównuje ścieżki do końca),
            // a dopiero potem zatrzymujemy strumienie, bo to może potrwać.
            let closed = [close_wav(mic.writer()), close_wav(system.writer())];
            let stopped = [mic.finish(), system.finish()];
            for e in closed.iter().chain(&stopped).filter_map(|r| r.as_ref().err()) {
                eprintln!("[capture] zatrzymanie nagrywania mieszanego: {e}");
            }
            mix_wav_files(&mic_part, &sys_part, &out).map_err(|e| {
                format!("{e}. Surowe nagrania zostały w {} i {}", mic_part.display(), sys_part.display())
            })?;
            let _ = std::fs::remove_file(&mic_part);
            let _ = std::fs::remove_file(&sys_part);
        }
    }
    Ok(out.to_string_lossy().into_owned())
}
