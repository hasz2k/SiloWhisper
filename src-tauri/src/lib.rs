mod audio;
mod commands;
#[cfg(target_os = "linux")]
mod linux_icon;

use commands::capture::CaptureState;
use commands::summarize::SummarizeState;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tauri::Manager;

/// Budowa do Microsoft Store: zmienna `SILOWHISPER_STORE` ustawiona przy kompilacji (`build.rs` przebudowuje przy jej zmianie).
pub const STORE_BUILD: bool = option_env!("SILOWHISPER_STORE").is_some();

pub struct AppState {
    pub cancel_flag: Arc<AtomicBool>,
}

#[cfg(target_os = "macos")]
const MAC_QUIT_ID: &str = "quit-by-closing";

/// Domyślne menu, ale „Zakończ” (Cmd+Q) zamyka okno: systemowe kończy program z pominięciem zapisu poprawek i notatki.
#[cfg(target_os = "macos")]
fn mac_menu(app: &tauri::AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{Menu, MenuItem};
    let menu = Menu::default(app)?;
    if let Some(first) = menu.items()?.first().and_then(|item| item.as_submenu().cloned()) {
        // Ostatnia pozycja menu programu to systemowe „Quit”.
        if let Some(last) = first.items()?.len().checked_sub(1) {
            first.remove_at(last)?;
        }
        let label = format!("Quit {}", app.package_info().name);
        first.append(&MenuItem::with_id(app, MAC_QUIT_ID, label, true, Some("Cmd+Q"))?)?;
    }
    Ok(menu)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let context = tauri::generate_context!();
    #[cfg(target_os = "linux")]
    linux_icon::setup(&context.package_info().name, &context.config().identifier);
    // Pierwsza wtyczka: drugie uruchomienie kończy się, zanim ruszy pliki trwającego nagrania, i pokazuje otwarte okno.
    let builder = tauri::Builder::default().plugin(tauri_plugin_single_instance::init(|app, _, _| {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
    }));
    // Wersja z Microsoft Store (MSIX, `scripts/build-windows-msix.ps1`): aktualizuje ją Sklep, własny updater jest wyłączony.
    let builder = if STORE_BUILD { builder } else { builder.plugin(tauri_plugin_updater::Builder::new().build()) };
    #[cfg(target_os = "macos")]
    let builder = builder.menu(mac_menu).on_menu_event(|app, event| {
        if event.id() != MAC_QUIT_ID {
            return;
        }
        match app.get_webview_window("main") {
            Some(window) => {
                // Pytanie o niezapisaną notatkę musi być widać.
                let _ = window.unminimize();
                let _ = window.set_focus();
                let _ = window.close();
            }
            None => app.exit(0),
        }
    });
    let app = builder
        .manage(AppState {
            cancel_flag: Arc::new(AtomicBool::new(false)),
        })
        .manage(CaptureState::default())
        .manage(commands::live::LiveState::default())
        .manage(SummarizeState::default())
        .manage(commands::link::LinkState::default())
        .manage(commands::playback::PlaybackState::default())
        .setup(|app| {
            commands::recordings::init(app.handle());
            Ok(())
        })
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
            commands::history::history_update,
            commands::history::note_get,
            commands::history::note_save,
            commands::note_export::export_note_pdf,
            commands::note_export::export_note_docx,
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
            commands::link::download_link,
            commands::link::cancel_link_download,
            commands::playback::playback_play,
            commands::playback::playback_stop,
            commands::recordings::recordings_info,
            commands::recordings::recordings_delete,
            commands::recordings::recordings_open,
            commands::capture::capture_supported,
            commands::capture::list_audio_sources,
            commands::capture::start_system_capture,
            commands::capture::rescue_interrupted_recording,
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
        .build(context)
        .expect("error while running tauri application");
    let mut restarting = false;
    app.run(move |handle, event| match event {
        // Restart po aktualizacji: Tauri uruchamia nową kopię dopiero po `Exit`.
        tauri::RunEvent::ExitRequested { code, .. } => restarting = code == Some(tauri::RESTART_EXIT_CODE),
        tauri::RunEvent::Exit => {
            commands::live::stop_session(&handle.state::<commands::live::LiveState>());
            // Zwykłe wyjście z wczytanym modelem kończy się na Macu awarią w sprzątaniu Metala (2026-12-26).
            // Procesy pomocnicze zakończyła już wtyczka shell, a dane są zapisane.
            if cfg!(target_os = "macos") && !restarting {
                handle.cleanup_before_exit();
                #[cfg(unix)]
                unsafe {
                    libc::_exit(0)
                }
            }
        }
        _ => {}
    });
}
