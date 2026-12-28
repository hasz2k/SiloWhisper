mod audio;
mod commands;
#[cfg(target_os = "linux")]
mod linux_icon;

use commands::capture::CaptureState;
use commands::summarize::SummarizeState;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

/// Budowa do Microsoft Store: zmienna `SILOWHISPER_STORE` ustawiona przy kompilacji (`build.rs` przebudowuje przy jej zmianie).
pub const STORE_BUILD: bool = option_env!("SILOWHISPER_STORE").is_some();

pub struct AppState {
    pub cancel_flag: Arc<AtomicBool>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let context = tauri::generate_context!();
    #[cfg(target_os = "linux")]
    linux_icon::setup(&context.package_info().name, &context.config().identifier);
    let builder = tauri::Builder::default();
    // Wersja z Microsoft Store (MSIX, `scripts/build-windows-msix.ps1`): aktualizuje ją Sklep, własny updater jest wyłączony.
    let builder = if STORE_BUILD { builder } else { builder.plugin(tauri_plugin_updater::Builder::new().build()) };
    builder
        .manage(AppState {
            cancel_flag: Arc::new(AtomicBool::new(false)),
        })
        .manage(CaptureState::default())
        .manage(commands::live::LiveState::default())
        .manage(SummarizeState::default())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_process::init())
        .invoke_handler(tauri::generate_handler![
            commands::transcribe::transcribe_file,
            commands::transcribe::cancel_transcription,
            commands::export::export_txt,
            commands::export::export_srt,
            commands::export::export_vtt,
            commands::export_pdf::export_pdf,
            commands::export_docx::export_docx,
            commands::history::history_add,
            commands::history::history_list,
            commands::history::history_get,
            commands::history::history_delete,
            commands::history::history_clear,
            commands::queue::expand_media_paths,
            commands::model::check_model,
            commands::model::list_models,
            commands::model::list_llm_models,
            commands::model::list_diarization_models,
            commands::model::list_parakeet_models,
            commands::license::license_status,
            commands::usage::pro_status,
            commands::apple_speech::apple_speech_available,
            commands::license::license_activate,
            commands::license::license_remove,
            commands::model::download_model,
            commands::model::delete_model,
            commands::capture::capture_supported,
            commands::capture::list_audio_sources,
            commands::capture::start_system_capture,
            commands::capture::stop_system_capture,
            commands::capture::capture_mix_supported,
            commands::capture::live_supported,
            commands::live::start_live,
            commands::live::stop_live,
            commands::diagnostics::get_diagnostic_logs,
            commands::summarize::check_llm_backend,
            commands::summarize::summarize_transcript,
            commands::summarize::cancel_summary,
            commands::summarize::list_ollama_models,
            commands::system::get_system_info,
            commands::devices::list_compute_devices,
            commands::devices::check_device_memory,
        ])
        .run(context)
        .expect("error while running tauri application");
}
