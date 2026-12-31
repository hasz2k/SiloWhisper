use serde::Serialize;
use tauri::State;

#[derive(Clone, Serialize)]
pub struct AudioSource {
    pub id: String,
    pub name: String,
    pub kind: String,
}

#[cfg(target_os = "linux")]
#[path = "capture_linux.rs"]
mod platform;

#[cfg(target_os = "macos")]
#[path = "capture_macos.rs"]
mod platform;

#[cfg(target_os = "windows")]
#[path = "capture_windows.rs"]
mod platform;

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
#[path = "capture_unsupported.rs"]
mod platform;

pub use platform::CaptureState;

/// Czy ten system obsługuje nagrywanie (interfejs ukrywa przycisk, gdy nie).
#[tauri::command]
pub fn capture_supported() -> bool {
    platform::SUPPORTED
}

#[tauri::command]
pub fn list_audio_sources() -> Result<Vec<AudioSource>, String> {
    platform::list_audio_sources()
}

/// Czy ten system umie nagrywać mikrofon i dźwięk systemowy naraz (krok 6 z v0.4.5).
#[tauri::command]
pub fn capture_mix_supported() -> bool {
    platform::MIX_SUPPORTED
}

/// Czy ten system ma napisy na żywo (wersja testowa).
#[tauri::command]
pub fn live_supported() -> bool {
    platform::LIVE_SUPPORTED
}

/// Pliki, które nagrywanie właśnie zapisuje (jeden albo dwa przy nagraniu mieszanym).
pub fn live_files(state: &CaptureState) -> Vec<std::path::PathBuf> {
    platform::live_files(state)
}

/// Plik, do którego trafia trwające nagranie; własną nazwę dostaje po zatrzymaniu.
fn capture_file() -> std::path::PathBuf {
    super::recordings::dir().join("ai_transkrypt_capture.wav")
}

/// Zwraca nazwę uratowanego nagrania, jeśli poprzednie przerwała awaria.
/// `mic_id` podane: nagrywanie mieszane (`source_id` to wtedy dźwięk systemowy).
/// Asynchroniczna: przełączanie słuchawek Bluetooth trwa do kilku sekund i nie może zamrozić okna.
#[tauri::command]
pub async fn start_system_capture(
    source_id: Option<String>,
    mic_id: Option<String>,
    state: State<'_, CaptureState>,
) -> Result<Option<String>, String> {
    let rescued = rescue(&state)?;
    match mic_id {
        Some(mic) => platform::start_mixed_capture(source_id, mic, &state),
        None => platform::start_system_capture(source_id, state),
    }?;
    Ok(rescued)
}

/// Ratuje nagranie przerwane awarią i zwraca jego nazwę. Wołane przy starcie okna,
/// żeby użytkownik dowiedział się od razu, a nie dopiero przy następnym nagraniu.
#[tauri::command]
pub async fn rescue_interrupted_recording(state: State<'_, CaptureState>) -> Result<Option<String>, String> {
    rescue(&state)
}

fn rescue(state: &CaptureState) -> Result<Option<String>, String> {
    let recording = capture_file();
    let mut rescued = None;
    // Gdy nagrywanie trwa, plik jest w użyciu, a start i tak skończy się błędem.
    if live_files(state).is_empty() {
        if let Some(saved) = super::capture_mix::rescue_interrupted(&recording)? {
            eprintln!("[capture] przerwane nagranie zachowane: {}", saved.display());
            rescued = saved.file_name().map(|n| n.to_string_lossy().into_owned());
        }
        // Ścieżki po przerwanym nagraniu mieszanym nie mogą przykleić się do nowego nagrania.
        super::capture_mix::remove_tracks(&recording);
    }
    Ok(rescued)
}

/// `file_stem` podane: nagranie dostaje niepowtarzalną nazwę `<file_stem>.wav`,
/// żeby kolejne nagranie nie nadpisało poprzedniego (kolejka, historia).
/// Asynchroniczna: zatrzymanie i miksowanie długiego nagrania nie może zamrozić okna.
#[tauri::command]
pub async fn stop_system_capture(
    file_stem: Option<String>,
    state: State<'_, CaptureState>,
    live: State<'_, super::live::LiveState>,
) -> Result<String, String> {
    // Napisy na żywo kończą się razem z nagraniem i zwalniają model przed pełną transkrypcją.
    super::live::stop_session(&live);
    let path = platform::stop_system_capture(state)?;
    match file_stem {
        Some(stem) => super::capture_mix::rename_recording(std::path::Path::new(&path), &stem)
            .map(|p| p.to_string_lossy().into_owned()),
        None => Ok(path),
    }
}
