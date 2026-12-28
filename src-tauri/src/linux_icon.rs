//! Ikona okna na Linuksie. Na Waylandzie system bierze ją z pliku `<nazwa programu>.desktop`,
//! a KDE porównuje nazwy co do litery. Paczki deb i rpm instalują `SiloWhisper.desktop`,
//! a program nazywa się `silowhisper`; AppImage nie instaluje niczego.

use std::path::{Path, PathBuf};

/// Po tej linii poznajemy własny plik. Pliku bez niej nie nadpisujemy.
const MARKER: &str = "X-SiloWhisper-AppImage=true";
const ICON: &[u8] = include_bytes!("../icons/128x128.png");

/// Wywołać przed startem okna. Brak ikony nie może zatrzymać programu, więc błędy tylko logujemy.
pub fn setup(product_name: &str, identifier: &str) {
    if let Some(appimage) = std::env::var_os("APPIMAGE") {
        let (Some(data), Some(program)) = (data_home(), program_name()) else { return };
        if let Err(e) = install_hidden_entry(&data, &program, product_name, identifier, Path::new(&appimage)) {
            eprintln!("[ikona] nie zapisano skrótu z ikoną: {e}");
        }
    } else if desktop_file_exists(&data_dirs(), product_name) {
        glib::set_prgname(Some(product_name));
    }
}

fn program_name() -> Option<String> {
    Some(std::env::current_exe().ok()?.file_name()?.to_str()?.to_string())
}

/// `~/.local/share` albo `$XDG_DATA_HOME` (według XDG liczy się tylko ścieżka bezwzględna).
fn data_home() -> Option<PathBuf> {
    let absolute = |name| std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
    absolute("XDG_DATA_HOME").or_else(|| absolute("HOME").map(|h| h.join(".local/share")))
}

fn data_dirs() -> Vec<PathBuf> {
    let system = std::env::var("XDG_DATA_DIRS").ok().filter(|v| !v.is_empty());
    let system = system.unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    data_home().into_iter().chain(system.split(':').map(PathBuf::from)).collect()
}

fn desktop_file_exists(dirs: &[PathBuf], name: &str) -> bool {
    dirs.iter().any(|d| d.join("applications").join(format!("{name}.desktop")).is_file())
}

/// Wartość `Exec` w cudzysłowie według Desktop Entry Specification.
fn quote_exec(path: &str) -> String {
    let mut out = String::from("\"");
    for c in path.chars() {
        match c {
            '\\' => out.push_str("\\\\\\\\"),
            '"' | '`' | '$' => {
                out.push_str("\\\\");
                out.push(c);
            }
            '%' => out.push_str("%%"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Zapisuje ikonę w katalogu danych programu i ukryty w menu skrót `<program>.desktop`.
fn install_hidden_entry(data: &Path, program: &str, product_name: &str, identifier: &str, appimage: &Path) -> std::io::Result<()> {
    let entry = data.join("applications").join(format!("{program}.desktop"));
    let current = match std::fs::read_to_string(&entry) {
        Ok(text) if !text.lines().any(|l| l == MARKER) => return Ok(()),
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    let icon = data.join(identifier).join("icon.png");
    let (Some(icon_path), Some(appimage)) = (icon.to_str(), appimage.to_str()) else { return Ok(()) };
    if [icon_path, appimage].iter().any(|p| p.chars().any(char::is_control)) {
        return Ok(());
    }

    if std::fs::read(&icon).ok().as_deref() != Some(ICON) {
        std::fs::create_dir_all(data.join(identifier))?;
        std::fs::write(&icon, ICON)?;
    }
    let text = format!(
        "[Desktop Entry]\nType=Application\nName={product_name}\nExec={}\nIcon={}\nStartupWMClass={program}\nTerminal=false\nNoDisplay=true\n{MARKER}\n",
        quote_exec(appimage),
        icon_path.replace('\\', "\\\\"),
    );
    if current.as_deref() != Some(text.as_str()) {
        std::fs::create_dir_all(data.join("applications"))?;
        std::fs::write(&entry, text)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn install(data: &Path, appimage: &str) -> String {
        install_hidden_entry(data, "silowhisper", "SiloWhisper", "pl.test", Path::new(appimage)).unwrap();
        std::fs::read_to_string(data.join("applications/silowhisper.desktop")).unwrap()
    }

    #[test]
    fn writes_hidden_entry_with_icon_and_follows_a_moved_appimage() {
        let dir = tempfile::tempdir().unwrap();
        let text = install(dir.path(), "/a/Silo Whisper.AppImage");
        assert!(text.contains("Exec=\"/a/Silo Whisper.AppImage\"\n") && text.contains("NoDisplay=true\n"));
        assert!(text.contains(&format!("Icon={}\n", dir.path().join("pl.test/icon.png").display())));
        assert_eq!(std::fs::read(dir.path().join("pl.test/icon.png")).unwrap(), ICON);
        assert!(install(dir.path(), "/b/x.AppImage").contains("Exec=\"/b/x.AppImage\"\n"));
    }

    #[test]
    fn keeps_a_file_made_by_someone_else() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("applications")).unwrap();
        std::fs::write(dir.path().join("applications/silowhisper.desktop"), "[Desktop Entry]\nName=Moje\n").unwrap();
        assert_eq!(install(dir.path(), "/a/x.AppImage"), "[Desktop Entry]\nName=Moje\n");
    }

    #[test]
    fn path_with_a_line_break_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        install_hidden_entry(dir.path(), "silowhisper", "SiloWhisper", "pl.test", Path::new("/a\nExec=zle")).unwrap();
        assert!(!dir.path().join("applications").exists());
    }

    #[test]
    fn exec_is_quoted() {
        assert_eq!(quote_exec("/a b/100%.AppImage"), "\"/a b/100%%.AppImage\"");
        assert_eq!(quote_exec("/$x"), "\"/\\\\$x\"");
    }

    #[test]
    fn desktop_file_name_must_match_exactly() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("applications")).unwrap();
        std::fs::write(dir.path().join("applications/SiloWhisper.desktop"), "").unwrap();
        let dirs = [dir.path().to_path_buf()];
        assert!(desktop_file_exists(&dirs, "SiloWhisper"));
        assert!(!desktop_file_exists(&dirs, "silowhisper"));
    }
}
