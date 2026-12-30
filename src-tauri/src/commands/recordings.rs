//! Folder na nagrania z programu i pliki pobrane z adresu. Zostają, dopóki użytkownik ich nie usunie.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

use crate::commands::capture::{live_files, CaptureState};
use crate::commands::queue::is_media_file;

static DIR: OnceLock<PathBuf> = OnceLock::new();

/// Zakłada folder przy starcie programu. Bez niego nagrywanie działa dalej w katalogu tymczasowym.
pub fn init(app: &AppHandle) {
    let dir = app.path().app_data_dir().map(|d| d.join("recordings"));
    match dir.map_err(|e| e.to_string()).and_then(|d| std::fs::create_dir_all(&d).map(|()| d).map_err(|e| e.to_string())) {
        Ok(d) => drop(DIR.set(d)),
        Err(e) => eprintln!("[recordings] brak folderu nagrań: {e}"),
    }
}

/// Gdzie zapisywać nagrania.
pub fn dir() -> PathBuf {
    DIR.get().cloned().unwrap_or_else(std::env::temp_dir)
}

/// Folder nagrań, nigdy katalog tymczasowy: do liczenia i usuwania.
fn own_dir() -> Result<&'static Path, String> {
    DIR.get().map(PathBuf::as_path).ok_or_else(|| "Brak folderu nagrań".to_string())
}

/// Nagrania, ich osobne ścieżki (`.track`) i niedokończone pobierania (`.part`). Obcych plików nie ruszamy.
fn files(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let ours = |p: &Path| is_media_file(p) || p.extension().is_some_and(|e| e == "track" || e == "part");
    Ok(std::fs::read_dir(dir)?.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file() && ours(p)).collect())
}

#[derive(Debug, PartialEq, Serialize)]
pub struct RecordingsInfo {
    /// Bez osobnych ścieżek i niedokończonych pobierań.
    count: usize,
    bytes: u64,
}

fn info(dir: &Path) -> std::io::Result<RecordingsInfo> {
    let files = files(dir)?;
    Ok(RecordingsInfo {
        count: files.iter().filter(|p| is_media_file(p)).count(),
        bytes: files.iter().filter_map(|p| p.metadata().ok()).map(|m| m.len()).sum(),
    })
}

fn delete_all(dir: &Path) -> std::io::Result<()> {
    files(dir)?.iter().try_for_each(std::fs::remove_file)
}

#[tauri::command]
pub async fn recordings_info() -> Result<RecordingsInfo, String> {
    info(own_dir()?).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn recordings_delete(state: State<'_, CaptureState>) -> Result<(), String> {
    if !live_files(&state).is_empty() {
        return Err("Nagrywanie już trwa".to_string());
    }
    delete_all(own_dir()?).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn recordings_open(app: AppHandle) -> Result<(), String> {
    app.opener().open_path(own_dir()?.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_and_deletes_only_recordings() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        for (name, len) in [("a.wav", 10), ("a.mic.track", 4), ("a.system.track", 4), ("b.mp3.part", 2), ("notatki.txt", 100)] {
            std::fs::write(dir.join(name), vec![0u8; len]).unwrap();
        }
        std::fs::create_dir(dir.join("folder.wav")).unwrap();
        assert_eq!(info(dir).unwrap(), RecordingsInfo { count: 1, bytes: 20 });
        delete_all(dir).unwrap();
        assert_eq!(info(dir).unwrap(), RecordingsInfo { count: 0, bytes: 0 });
        assert!(dir.join("notatki.txt").exists() && dir.join("folder.wav").exists());
    }
}
