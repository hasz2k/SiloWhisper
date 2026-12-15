#[cfg(target_os = "windows")]
mod audio_route_windows;
pub mod capture;
pub mod capture_mix;
pub mod diagnostics;
pub mod diarize;
pub mod export;
pub mod license;
pub mod export_docx;
pub mod export_pdf;
pub mod history;
pub mod model;
pub mod queue;
pub mod summarize;
pub mod system;
pub mod transcribe;
pub mod usage;
pub mod vad;
