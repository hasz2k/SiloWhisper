//! Systemy bez nagrywania (inne niż Linux, macOS i Windows). Interfejs ukrywa przycisk, gdy `SUPPORTED` = false.
use super::AudioSource;
use tauri::State;

pub const SUPPORTED: bool = false;

#[derive(Default)]
pub struct CaptureState;

const MESSAGE: &str = "Nagrywanie nie jest jeszcze dostępne w tym systemie";

pub fn list_audio_sources() -> Result<Vec<AudioSource>, String> {
    Ok(Vec::new())
}

pub fn start_system_capture(
    _source_id: Option<String>,
    _state: State<CaptureState>,
) -> Result<(), String> {
    Err(MESSAGE.to_string())
}

pub const MIX_SUPPORTED: bool = false;

/// Napisy na żywo: jeszcze nie w tym systemie.
pub const LIVE_SUPPORTED: bool = false;

pub fn live_files(_state: &CaptureState) -> Vec<std::path::PathBuf> {
    Vec::new()
}

/// Nagrywanie mikrofonu i dźwięku systemowego naraz: jeszcze nie na tym systemie (krok 6, najpierw Linux).
pub fn start_mixed_capture(
    _system_id: Option<String>,
    _mic_id: String,
    _state: &CaptureState,
) -> Result<(), String> {
    Err("Nagrywanie mikrofonu i dźwięku systemowego naraz nie jest jeszcze dostępne w tym systemie".to_string())
}

pub fn stop_system_capture(_state: State<CaptureState>) -> Result<String, String> {
    Err(MESSAGE.to_string())
}
