//! Nagrywanie na Windows przez WASAPI (cpal).
//! Urządzenie wyjściowe (głośniki, słuchawki) nagrywa się w trybie loopback, czyli to, co słychać.
//! Urządzenie wejściowe (mikrofon) nagrywa się zwyczajnie.
//! Plik WAV ma jeden kanał i częstotliwość urządzenia; dekoder przy transkrypcji przelicza na 16 kHz.
use super::AudioSource;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Data, SampleFormat};
use std::fs::File;
use std::io::BufWriter;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;
use tauri::State;

pub const SUPPORTED: bool = true;

type SharedWriter = Arc<Mutex<Option<hound::WavWriter<BufWriter<File>>>>>;

struct Session {
    stop_tx: mpsc::Sender<()>,
    handle: JoinHandle<Result<(), String>>,
    path: String,
}

#[derive(Default)]
pub struct CaptureState {
    session: Mutex<Option<Session>>,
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
            name: "Default system audio".to_string(),
            kind: "system".to_string(),
        },
        AudioSource {
            id: "default-mic".to_string(),
            name: "Default microphone".to_string(),
            kind: "mic".to_string(),
        },
    ];

    let host = cpal::default_host();
    if let Ok(devices) = host.output_devices() {
        for device in devices {
            if let Ok(id) = device.id() {
                sources.push(AudioSource {
                    id: id.to_string(),
                    name: device_name(&device),
                    kind: "system".to_string(),
                });
            }
        }
    }
    if let Ok(devices) = host.input_devices() {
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

/// Przy ciszy WASAPI loopback nie dostarcza żadnych pakietów, więc nagranie traciłoby przerwy.
/// Strumień ciszy grany na tym samym wyjściu sprawia, że dane płyną bez przerwy.
fn silence_keepalive(
    device: &cpal::Device,
    config: &cpal::SupportedStreamConfig,
) -> Result<cpal::Stream, String> {
    // Bufor wyjściowy jest już wypełniony ciszą, więc wywołanie zwrotne nic nie robi.
    let stream = device
        .build_output_stream_raw(
            config.config(),
            config.sample_format(),
            |_: &mut Data, _: &cpal::OutputCallbackInfo| {},
            |e: cpal::Error| eprintln!("Błąd strumienia ciszy: {}", e),
            Some(Duration::from_secs(5)),
        )
        .map_err(|e| format!("Nie można otworzyć strumienia ciszy: {}", e))?;
    stream
        .play()
        .map_err(|e| format!("Nie można uruchomić strumienia ciszy: {}", e))?;
    Ok(stream)
}

fn is_loopback(device: &cpal::Device) -> bool {
    device.supports_output() && !device.supports_input()
}

/// Zwraca urządzenie i jego domyślną konfigurację (wyjściową dla loopbacku, wejściową dla mikrofonu).
fn pick_device(selected: &str) -> Result<(cpal::Device, cpal::SupportedStreamConfig), String> {
    let host = cpal::default_host();
    let device = match selected {
        "default-system" => host
            .default_output_device()
            .ok_or_else(|| "Nie można znaleźć domyślnego wyjścia audio".to_string())?,
        "default-mic" => host
            .default_input_device()
            .ok_or_else(|| "Nie można znaleźć domyślnego mikrofonu".to_string())?,
        other => {
            let id: cpal::DeviceId = other
                .parse()
                .map_err(|e| format!("Nieprawidłowy identyfikator urządzenia: {}", e))?;
            host.device_by_id(&id)
                .ok_or_else(|| "Wybrane urządzenie audio jest niedostępne".to_string())?
        }
    };

    // Urządzenie wyjściowe nagrywamy przez loopback, więc bierzemy jego format wyjściowy.
    let config = if is_loopback(&device) {
        device.default_output_config()
    } else {
        device.default_input_config()
    }
    .map_err(|e| format!("Nie można odczytać formatu urządzenia: {}", e))?;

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

fn build_stream(
    device: &cpal::Device,
    config: &cpal::SupportedStreamConfig,
    writer: SharedWriter,
) -> Result<cpal::Stream, String> {
    let format = config.sample_format();
    if !matches!(format, SampleFormat::F32 | SampleFormat::I16 | SampleFormat::I32) {
        return Err(format!("Nieobsługiwany format próbek urządzenia: {:?}", format));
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
    let err_cb = |e: cpal::Error| eprintln!("Błąd strumienia audio: {}", e);

    device
        .build_input_stream_raw(
            config.config(),
            format,
            data_cb,
            err_cb,
            Some(Duration::from_secs(5)),
        )
        .map_err(|e| format!("Nie można otworzyć strumienia audio: {}", e))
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
    let temp_path = std::env::temp_dir().join("ai_transkrypt_capture.wav");
    let path_str = temp_path.to_string_lossy().to_string();

    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
    let (stop_tx, stop_rx) = mpsc::channel::<()>();

    // Strumień cpal żyje w osobnym wątku: nie musi być Send, a wątek kończy go na sygnał stopu.
    let handle = std::thread::spawn(move || -> Result<(), String> {
        let setup = (|| {
            let (device, config) = pick_device(&selected)?;
            let spec = hound::WavSpec {
                channels: 1,
                sample_rate: config.sample_rate(),
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            };
            let wav = hound::WavWriter::create(&temp_path, spec)
                .map_err(|e| format!("Nie można utworzyć pliku WAV: {}", e))?;
            let writer: SharedWriter = Arc::new(Mutex::new(Some(wav)));
            let keepalive = if is_loopback(&device) {
                Some(silence_keepalive(&device, &config)?)
            } else {
                None
            };
            let stream = build_stream(&device, &config, Arc::clone(&writer))?;
            stream
                .play()
                .map_err(|e| format!("Nie udało się uruchomić nagrywania: {}", e))?;
            Ok::<_, String>((stream, keepalive, writer))
        })();

        let (stream, keepalive, writer) = match setup {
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
        drop(keepalive);

        let wav = writer.lock().map_err(|_| "Błąd blokady pliku WAV".to_string())?.take();
        if let Some(w) = wav {
            w.finalize()
                .map_err(|e| format!("Błąd zapisu nagłówka WAV: {}", e))?;
        }
        Ok(())
    });

    match ready_rx.recv() {
        Ok(Ok(())) => {
            *session_guard = Some(Session {
                stop_tx,
                handle,
                path: path_str,
            });
            Ok(())
        }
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

    let _ = session.stop_tx.send(());
    session
        .handle
        .join()
        .map_err(|_| "Wątek nagrywania zakończył się błędem".to_string())??;
    Ok(session.path)
}
