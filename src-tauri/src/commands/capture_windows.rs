//! Nagrywanie na Windows przez WASAPI (cpal).
//! Urządzenie wyjściowe (głośniki, słuchawki) nagrywa się w trybie loopback, czyli to, co słychać.
//! Urządzenie wejściowe (mikrofon) nagrywa się zwyczajnie.
//! Plik WAV ma jeden kanał i częstotliwość urządzenia; dekoder przy transkrypcji przelicza na 16 kHz.
use crate::commands::audio_route_windows::{self as route, Switched};
use super::AudioSource;
use crate::commands::capture_mix::mix_wav_files;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Data, SampleFormat};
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

/// Jedno trwające nagranie jednego urządzenia do jednego pliku WAV.
/// Strumień cpal żyje w osobnym wątku (nie musi być Send), który kończy go na sygnał stopu.
struct Recording {
    stop_tx: mpsc::Sender<()>,
    handle: JoinHandle<()>,
    writer: SharedWriter,
}

impl Recording {
    /// Zatrzymuje strumień i zamyka plik (jeśli nie został zamknięty wcześniej).
    fn finish(self) -> Result<(), String> {
        let _ = self.stop_tx.send(());
        let joined = self.handle.join();
        close_wav(&self.writer)?;
        joined.map_err(|_| "Wątek nagrywania zakończył się błędem".to_string())
    }
}

enum Session {
    /// Jedno źródło, od razu do `capture_path()`.
    Single(Recording),
    /// Mikrofon i dźwięk systemowy naraz, każde do swojego pliku; po zatrzymaniu miksowane do `capture_path()`.
    Mixed {
        mic: Recording,
        system: Recording,
        mic_part: PathBuf,
        sys_part: PathBuf,
        /// Domyślne wyjście przełączone na zestaw słuchawkowy; przywracane po zatrzymaniu.
        route: Option<Switched>,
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

fn capture_path() -> PathBuf {
    std::env::temp_dir().join("ai_transkrypt_capture.wav")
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
    label: &'static str,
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
    let err_cb = move |e: cpal::Error| eprintln!("[capture] błąd strumienia ({label}): {e}");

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

/// Jakiego rodzaju urządzenia oczekujemy (nagranie mieszane sprawdza, że źródła nie są zamienione).
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Any,
    Mic,
    System,
}

/// Nagrywa jedno urządzenie (`selected`) do pliku `path`. Wraca, gdy strumień już działa.
fn start_recording(selected: String, path: PathBuf, kind: Kind) -> Result<Recording, String> {
    let (ready_tx, ready_rx) = mpsc::channel::<Result<SharedWriter, String>>();
    let (stop_tx, stop_rx) = mpsc::channel::<()>();

    let handle = std::thread::spawn(move || {
        let setup = (|| {
            let (device, config) = pick_device(&selected)?;
            let loopback = is_loopback(&device);
            eprintln!(
                "[capture] {} „{}”: {} Hz, {} kan., {:?}",
                if loopback { "dźwięk systemowy" } else { "mikrofon" },
                device_name(&device),
                config.sample_rate(),
                config.channels(),
                config.sample_format()
            );
            match kind {
                Kind::Mic if loopback => {
                    return Err("Jako mikrofon wybrano urządzenie wyjściowe".to_string())
                }
                Kind::System if !loopback => {
                    return Err("Jako dźwięk systemowy wybrano urządzenie wejściowe".to_string())
                }
                _ => {}
            }
            let spec = hound::WavSpec {
                channels: 1,
                sample_rate: config.sample_rate(),
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            };
            let wav = hound::WavWriter::create(&path, spec)
                .map_err(|e| format!("Nie można utworzyć pliku WAV: {}", e))?;
            let writer: SharedWriter = Arc::new(Mutex::new(Some(wav)));
            let keepalive = if loopback {
                Some(silence_keepalive(&device, &config)?)
            } else {
                None
            };
            let label = if loopback { "dźwięk systemowy" } else { "mikrofon" };
            let stream = build_stream(&device, &config, Arc::clone(&writer), label)?;
            stream
                .play()
                .map_err(|e| format!("Nie udało się uruchomić nagrywania: {}", e))?;
            Ok::<_, String>((stream, keepalive, writer))
        })();

        let (stream, keepalive) = match setup {
            Ok((stream, keepalive, writer)) => {
                let _ = ready_tx.send(Ok(writer));
                (stream, keepalive)
            }
            Err(e) => {
                let _ = ready_tx.send(Err(e));
                return;
            }
        };

        // Czekamy na stop (albo na zamknięcie kanału, gdy stan zniknie).
        let _ = stop_rx.recv();
        drop(stream);
        drop(keepalive);
    });

    match ready_rx.recv() {
        Ok(Ok(writer)) => Ok(Recording { stop_tx, handle, writer }),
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

pub fn start_system_capture(
    source_id: Option<String>,
    state: State<CaptureState>,
) -> Result<(), String> {
    let mut session_guard = state.session.lock().unwrap();
    if session_guard.is_some() {
        return Err("Nagrywanie już trwa".to_string());
    }

    let selected = source_id.unwrap_or_else(|| "default-system".to_string());
    let recording = start_recording(selected, capture_path(), Kind::Any)?;
    *session_guard = Some(Session::Single(recording));
    Ok(())
}

pub const MIX_SUPPORTED: bool = true;

/// Napisy na żywo czytają pliki nagrania w trakcie zapisu (Windows pozwala czytać plik otwarty do zapisu).
pub const LIVE_SUPPORTED: bool = true;

/// Pliki zapisywane teraz przez nagrywanie (dla napisów na żywo); pusto, gdy nic się nie nagrywa.
pub fn live_files(state: &CaptureState) -> Vec<PathBuf> {
    match state.session.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        None => Vec::new(),
        Some(Session::Single(_)) => vec![capture_path()],
        Some(Session::Mixed { mic_part, sys_part, .. }) => vec![mic_part.clone(), sys_part.clone()],
    }
}

/// Nagrywa mikrofon i dźwięk systemowy (loopback wybranego wyjścia) naraz, każde do osobnego pliku;
/// miksuje je `stop_system_capture`.
pub fn start_mixed_capture(
    system_id: Option<String>,
    mic_id: String,
    state: &CaptureState,
) -> Result<(), String> {
    let mut session_guard = state.session.lock().unwrap();
    if session_guard.is_some() {
        return Err("Nagrywanie już trwa".to_string());
    }

    let tmp = std::env::temp_dir();
    // Nazwa z czasem startu: gdy miksowanie się nie uda, następne nagranie nie skasuje surowych plików.
    let id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let mic_part = tmp.join(format!("silowhisper-mix-mic-{id}.wav"));
    let sys_part = tmp.join(format!("silowhisper-mix-sys-{id}.wav"));

    // Najpierw mikrofon: jego otwarcie przełącza słuchawki Bluetooth w tryb zestawu słuchawkowego,
    // a domyślne wyjście może się wtedy zmienić. Wyjście wybrane przez użytkownika otwieramy po tym.
    let mic_endpoint = endpoint_id(&mic_id);
    let mic = start_recording(mic_id, mic_part.clone(), Kind::Mic).inspect_err(|_| {
        let _ = std::fs::remove_file(&mic_part);
    })?;
    let system_id = system_id.unwrap_or_else(|| "default-system".to_string());

    // Słuchawki Bluetooth z otwartym mikrofonem nie grają w trybie stereo: dźwięk przenosimy na ich
    // wyjście „zestaw słuchawkowy” i to wyjście nagrywamy. Błąd przełączenia nie przerywa nagrania.
    let (system_id, route) = match route::switch_to_headset(mic_endpoint, endpoint_id(&system_id)) {
        Ok(Some((headset, switched))) => {
            eprintln!("[capture] wyjście przełączone na zestaw słuchawkowy na czas nagrania");
            (cpal::DeviceId::new(cpal::HostId::Wasapi, headset).to_string(), Some(switched))
        }
        Ok(None) => (system_id, None),
        Err(e) => {
            eprintln!("[capture] nie przełączono wyjścia na zestaw słuchawkowy: {e}");
            (system_id, None)
        }
    };

    let system = match start_recording(system_id, sys_part.clone(), Kind::System) {
        Ok(s) => s,
        Err(e) => {
            let _ = mic.finish();
            if let Some(r) = route {
                r.restore();
            }
            let _ = std::fs::remove_file(&mic_part);
            let _ = std::fs::remove_file(&sys_part);
            return Err(e);
        }
    };
    *session_guard = Some(Session::Mixed { mic, system, mic_part, sys_part, route });
    Ok(())
}

/// Identyfikator punktu końcowego WASAPI z identyfikatora źródła; `None` dla „domyślnego” urządzenia.
fn endpoint_id(source_id: &str) -> Option<String> {
    match source_id {
        "default-system" | "default-mic" => None,
        other => other.parse::<cpal::DeviceId>().ok().map(|id| id.id().to_string()),
    }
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
        Session::Mixed { mic, system, mic_part, sys_part, route } => {
            // Oba pliki zamykamy w tej samej chwili (mikser wyrównuje ścieżki do końca),
            // a dopiero potem zatrzymujemy strumienie, bo to może potrwać.
            let closed = [close_wav(&mic.writer), close_wav(&system.writer)];
            let stopped = [mic.finish(), system.finish()];
            for e in closed.iter().chain(&stopped).filter_map(|r| r.as_ref().err()) {
                eprintln!("[capture] zatrzymanie nagrywania mieszanego: {e}");
            }
            // Po zamknięciu mikrofonu słuchawki wracają do trybu stereo; wtedy przywracamy wyjście.
            if let Some(r) = route {
                r.restore();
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
