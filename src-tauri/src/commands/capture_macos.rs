//! Nagrywanie na macOS.
//! Dźwięk systemowy: ScreenCaptureKit (macOS 13+).
//! Mikrofon: CoreAudio przez cpal. Plik WAV ma jeden kanał i częstotliwość urządzenia;
//! dekoder przy transkrypcji przelicza na 16 kHz.
use super::AudioSource;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Data, SampleFormat};
use screencapturekit::prelude::*;
use std::fs::File;
use std::io::BufWriter;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;
use tauri::State;

pub const SUPPORTED: bool = true;

type SharedWriter = Arc<Mutex<Option<hound::WavWriter<BufWriter<File>>>>>;

enum Session {
    /// Dźwięk systemowy przez ScreenCaptureKit.
    System {
        stream: SCStream,
        writer: SharedWriter,
        path: String,
    },
    /// Mikrofon przez cpal. Strumień żyje w osobnym wątku, który kończy go na sygnał stopu.
    Mic {
        stop_tx: mpsc::Sender<()>,
        handle: JoinHandle<Result<(), String>>,
        path: String,
    },
}

#[derive(Default)]
pub struct CaptureState {
    session: Mutex<Option<Session>>,
}

fn capture_path() -> std::path::PathBuf {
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
    let session = if selected == "default-system" {
        start_screencapture()?
    } else {
        start_mic(selected)?
    };
    *session_guard = Some(session);
    Ok(())
}

fn start_screencapture() -> Result<Session, String> {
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

    let temp_path = capture_path();
    let path_str = temp_path.to_string_lossy().to_string();

    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 16000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };

    let wav_writer = hound::WavWriter::create(&temp_path, spec)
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

    Ok(Session::System {
        stream,
        writer: shared_writer,
        path: path_str,
    })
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

fn start_mic(selected: String) -> Result<Session, String> {
    let temp_path = capture_path();
    let path = temp_path.to_string_lossy().to_string();

    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
    let (stop_tx, stop_rx) = mpsc::channel::<()>();

    // Strumień cpal nie musi być Send, więc tworzymy go i kończymy w jednym wątku.
    let handle = std::thread::spawn(move || -> Result<(), String> {
        let setup = (|| {
            let (device, config) = pick_input(&selected)?;
            let spec = hound::WavSpec {
                channels: 1,
                sample_rate: config.sample_rate(),
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            };
            let wav = hound::WavWriter::create(&temp_path, spec)
                .map_err(|e| format!("Nie można utworzyć pliku WAV: {}", e))?;
            let writer: SharedWriter = Arc::new(Mutex::new(Some(wav)));
            let stream = build_input_stream(&device, &config, Arc::clone(&writer))?;
            stream
                .play()
                .map_err(|e| format!("Nie udało się uruchomić nagrywania z mikrofonu: {}", e))?;
            Ok::<_, String>((stream, writer))
        })();

        let (stream, writer) = match setup {
            Ok(v) => {
                let _ = ready_tx.send(Ok(()));
                v
            }
            Err(e) => {
                let _ = ready_tx.send(Err(e.clone()));
                return Err(e);
            }
        };

        // Czekamy na stop (albo na zamknięcie kanału, gdy stan zniknie).
        let _ = stop_rx.recv();
        drop(stream);

        let wav = writer.lock().map_err(|_| "Błąd blokady pliku WAV".to_string())?.take();
        if let Some(w) = wav {
            w.finalize()
                .map_err(|e| format!("Błąd zapisu nagłówka WAV: {}", e))?;
        }
        Ok(())
    });

    match ready_rx.recv() {
        Ok(Ok(())) => Ok(Session::Mic { stop_tx, handle, path }),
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

pub const MIX_SUPPORTED: bool = false;

/// Nagrywanie mikrofonu i dźwięku systemowego naraz: jeszcze nie na tym systemie (krok 6, najpierw Linux).
pub fn start_mixed_capture(
    _system_id: Option<String>,
    _mic_id: String,
    _state: &CaptureState,
) -> Result<(), String> {
    Err("Nagrywanie mikrofonu i dźwięku systemowego naraz nie jest jeszcze dostępne w tym systemie".to_string())
}

pub fn stop_system_capture(state: State<CaptureState>) -> Result<String, String> {
    let session = state
        .session
        .lock()
        .unwrap()
        .take()
        .ok_or_else(|| "Nagrywanie nie jest aktywne".to_string())?;

    match session {
        Session::System { stream, writer, path } => {
            let _ = stream.stop_capture();
            if let Ok(mut guard) = writer.lock() {
                if let Some(w) = guard.take() {
                    w.finalize()
                        .map_err(|e| format!("Błąd zapisu nagłówka WAV: {}", e))?;
                }
            }
            Ok(path)
        }
        Session::Mic { stop_tx, handle, path } => {
            let _ = stop_tx.send(());
            handle
                .join()
                .map_err(|_| "Wątek nagrywania zakończył się błędem".to_string())??;
            Ok(path)
        }
    }
}
