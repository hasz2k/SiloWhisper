//! Kolejka wielu plików: zamiana upuszczonych lub wybranych ścieżek (pliki i foldery)
//! na listę plików audio/wideo do transkrypcji.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Rozszerzenia obsługiwane przez transkrypcję (małe litery, bez kropki).
/// Ta sama lista jest w `src/components/DropZone.tsx` (ACCEPTED).
/// Każdy sprawdzony 2026-12-31. Nie działają: AVI, WMA, AMR, TS i MP2 (brak czytnika) oraz dźwięk AC-3 i wielokanałowy AAC lub Opus.
pub const MEDIA_EXTENSIONS: &[&str] = &[
    "mp3", "wav", "m4a", "ogg", "opus", "flac", "aac", "mp4", "mov", "mkv", "webm", "m4v", "3gp", "m4b", "oga", "mka", "aiff",
    "aif", "caf",
];

pub fn is_media_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| MEDIA_EXTENSIONS.contains(&ext.to_lowercase().as_str()))
}

/// Zamienia ścieżki na listę plików do kolejki, z zachowaniem kolejności podania.
/// Folder: jego pliki audio/wideo (bez podfolderów), posortowane po nazwie bez względu na wielkość liter.
/// Plik: zostaje, jeśli ma obsługiwane rozszerzenie. Resztę, w tym nieistniejące ścieżki i powtórzenia, pomija.
pub fn expand_media_paths_inner(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for path in paths {
        let found: Vec<PathBuf> = if path.is_dir() {
            let Ok(entries) = std::fs::read_dir(path) else {
                continue;
            };
            let mut files: Vec<PathBuf> = entries
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.is_file() && is_media_file(p))
                .collect();
            files.sort_by_key(|p| {
                p.file_name()
                    .map(|n| n.to_string_lossy().to_lowercase())
                    .unwrap_or_default()
            });
            files
        } else if path.is_file() && is_media_file(path) {
            vec![path.clone()]
        } else {
            continue;
        };
        for p in found {
            if seen.insert(p.clone()) {
                out.push(p);
            }
        }
    }
    out
}

#[tauri::command]
pub fn expand_media_paths(paths: Vec<String>) -> Vec<String> {
    let input: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    expand_media_paths_inner(&input)
        .into_iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("silowhisper-queue-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn media_extension_is_case_insensitive() {
        assert!(is_media_file(Path::new("/x/a.MP3")));
        assert!(is_media_file(Path::new("b.wav")));
        assert!(!is_media_file(Path::new("c.txt")));
        assert!(!is_media_file(Path::new("noext")));
        assert!(!is_media_file(Path::new(".mp3")));
    }

    #[test]
    fn folder_is_expanded_sorted_non_recursive() {
        let dir = tmp_dir("folder");
        for f in ["b.mp3", "a.WAV", "notes.txt", "c.mkv"] {
            fs::write(dir.join(f), b"x").unwrap();
        }
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("sub").join("deep.mp3"), b"x").unwrap();
        let got = expand_media_paths_inner(&[dir.clone()]);
        assert_eq!(got, vec![dir.join("a.WAV"), dir.join("b.mp3"), dir.join("c.mkv")]);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn files_kept_in_order_others_dropped_duplicates_removed() {
        let dir = tmp_dir("files");
        let a = dir.join("z.mp3");
        let b = dir.join("a.ogg");
        let txt = dir.join("x.txt");
        for p in [&a, &b, &txt] {
            fs::write(p, b"x").unwrap();
        }
        let missing = dir.join("missing.mp3");
        let got = expand_media_paths_inner(&[a.clone(), txt, missing, b.clone(), a.clone()]);
        assert_eq!(got, vec![a, b]);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn folder_and_file_mix_without_duplicates() {
        let dir = tmp_dir("mix");
        let a = dir.join("a.mp3");
        fs::write(&a, b"x").unwrap();
        let got = expand_media_paths_inner(&[a.clone(), dir.clone()]);
        assert_eq!(got, vec![a]);
        fs::remove_dir_all(&dir).unwrap();
    }
}
