//! Wybór urządzenia do obliczeń: karta graficzna, procesor albo automatycznie.
//!
//! Wybór zapisujemy jako `nazwa#n` (n: numer wśród kart o tej samej nazwie), a nie jako numer karty,
//! bo numery zmieniają się po dołożeniu karty albo zmianie sterownika.

use serde::Serialize;
use std::ffi::CStr;
use whisper_rs::whisper_rs_sys as sys;
use whisper_rs::WhisperContextParameters;

/// Wybór „Tylko procesor”.
pub const CPU: &str = "cpu";

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Device {
    /// `nazwa#n`, tak zapisujemy wybór użytkownika.
    pub id: String,
    pub name: String,
    pub memory_gb: f32,
}

/// Dokleja do nazw numer wśród takich samych nazw: dwie jednakowe karty dostają różne id.
fn ids(names: &[&str]) -> Vec<String> {
    names
        .iter()
        .enumerate()
        .map(|(i, name)| format!("{name}#{}", names[..i].iter().filter(|n| *n == name).count()))
        .collect()
}

/// Karty w tej samej kolejności, w jakiej liczy je Whisper (`whisper_backend_init_gpu`), więc pozycja
/// na liście to `gpu_device`. Bez sterownika Vulkan lista jest pusta
/// (`whisper_rs::vulkan::list_devices` rzuca wtedy wyjątek C++ i zamyka program).
pub fn gpus() -> Vec<Device> {
    let mut found: Vec<(String, f32)> = Vec::new();
    // SAFETY: rejestr urządzeń ggml jest statyczny, a wskaźniki z niego żyją do końca programu.
    unsafe {
        for i in 0..sys::ggml_backend_dev_count() {
            let dev = sys::ggml_backend_dev_get(i);
            let kind = sys::ggml_backend_dev_type(dev);
            if kind != sys::ggml_backend_dev_type_GGML_BACKEND_DEVICE_TYPE_GPU
                && kind != sys::ggml_backend_dev_type_GGML_BACKEND_DEVICE_TYPE_IGPU
            {
                continue;
            }
            let name = sys::ggml_backend_dev_description(dev);
            let name = if name.is_null() { "GPU".into() } else { CStr::from_ptr(name).to_string_lossy().trim().to_string() };
            let (mut free, mut total) = (0usize, 0usize);
            sys::ggml_backend_dev_memory(dev, &mut free, &mut total);
            found.push((name, total as f32 / (1024.0 * 1024.0 * 1024.0)));
        }
    }
    let ids = ids(&found.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>());
    ids.into_iter().zip(found).map(|(id, (name, memory_gb))| Device { id, name, memory_gb }).collect()
}

#[tauri::command]
pub async fn list_compute_devices() -> Result<Vec<Device>, String> {
    tokio::task::spawn_blocking(gpus).await.map_err(|e| e.to_string())
}

/// Parametry Whispera dla wyboru użytkownika. Puste albo nieznane urządzenie: automatycznie (pierwsza karta).
pub fn whisper_params(choice: Option<&str>) -> WhisperContextParameters<'static> {
    let mut params = WhisperContextParameters::default();
    match choice.filter(|c| !c.is_empty()) {
        None => {}
        Some(CPU) => {
            params.use_gpu(false);
        }
        Some(id) => match gpus().iter().position(|d| d.id == id) {
            Some(index) => {
                params.gpu_device(index as i32);
            }
            None => eprintln!("[devices] nie ma urządzenia „{id}”, wybieram automatycznie"),
        },
    }
    params
}

/// Urządzenia z `llama-server --list-devices`: (nazwa dla `--device`, nazwa karty).
/// Wiersz: `  Vulkan1: NVIDIA GeForce GT 1030 (2294 MiB, 2221 MiB free)`.
fn parse_llama_devices(output: &str) -> Vec<(String, String)> {
    output
        .lines()
        .skip_while(|l| !l.starts_with("Available devices"))
        .skip(1)
        .filter_map(|l| {
            let (device, rest) = l.trim().split_once(": ")?;
            // Nazwa karty sama może mieć nawiasy, więc tniemy na ostatnim.
            let name = rest.rsplit_once(" (").map_or(rest, |(name, _)| name);
            Some((device.to_string(), name.trim().to_string()))
        })
        .collect()
}

/// Argumenty llama-server dla wyboru użytkownika. `list_output`: wynik `--list-devices`
/// (potrzebny tylko dla konkretnej karty, zob. `needs_device_list`).
pub fn llama_args(choice: Option<&str>, list_output: &str) -> Vec<String> {
    let args = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    match choice.filter(|c| !c.is_empty()) {
        None => args(&["-ngl", "99"]),
        Some(CPU) => args(&["--device", "none", "-ngl", "0"]),
        Some(id) => {
            let devices = parse_llama_devices(list_output);
            let ids = ids(&devices.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>());
            match ids.iter().position(|i| i == id) {
                Some(i) => args(&["--device", &devices[i].0, "-ngl", "99"]),
                None => {
                    eprintln!("[devices] llama-server nie widzi „{id}”, wybieram automatycznie");
                    args(&["-ngl", "99"])
                }
            }
        }
    }
}

/// Czy do wyboru trzeba zapytać llama-server o listę kart.
pub fn needs_device_list(choice: Option<&str>) -> bool {
    choice.is_some_and(|c| !c.is_empty() && c != CPU)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "load_backend: loaded Vulkan backend\nAvailable devices:\n  Vulkan0: AMD Radeon RX 5500 XT (RADV NAVI14) (8192 MiB, 7544 MiB free)\n  Vulkan1: NVIDIA GeForce GT 1030 (2294 MiB, 2221 MiB free)\n  Vulkan2: NVIDIA GeForce GT 1030 (2294 MiB, 2221 MiB free)\n";

    #[test]
    fn same_cards_get_different_ids() {
        assert_eq!(ids(&["A", "B", "A"]), ["A#0", "B#0", "A#1"]);
        assert!(ids(&[]).is_empty());
    }

    #[test]
    fn parses_llama_device_list() {
        let d = parse_llama_devices(LIST);
        assert_eq!(d.len(), 3);
        assert_eq!(d[0], ("Vulkan0".into(), "AMD Radeon RX 5500 XT (RADV NAVI14)".into()));
        assert_eq!(d[1], ("Vulkan1".into(), "NVIDIA GeForce GT 1030".into()));
        assert!(parse_llama_devices("Available devices:\n  (none)\n").is_empty());
        assert!(parse_llama_devices("").is_empty());
    }

    #[test]
    fn llama_gets_the_chosen_card() {
        assert_eq!(llama_args(None, ""), ["-ngl", "99"]);
        assert_eq!(llama_args(Some(""), ""), ["-ngl", "99"]);
        assert_eq!(llama_args(Some(CPU), ""), ["--device", "none", "-ngl", "0"]);
        assert_eq!(llama_args(Some("NVIDIA GeForce GT 1030#1"), LIST), ["--device", "Vulkan2", "-ngl", "99"]);
        // Karta wyjęta z komputera: automatycznie zamiast błędu.
        assert_eq!(llama_args(Some("RTX 4090#0"), LIST), ["-ngl", "99"]);
        assert!(needs_device_list(Some("RTX 4090#0")));
        assert!(!needs_device_list(Some(CPU)) && !needs_device_list(Some("")) && !needs_device_list(None));
    }

    #[test]
    fn whisper_params_follow_the_choice() {
        assert!(!whisper_params(Some(CPU)).use_gpu);
        let auto = WhisperContextParameters::default();
        for choice in [None, Some(""), Some("nie ma takiej karty#0")] {
            let p = whisper_params(choice);
            assert_eq!((p.use_gpu, p.gpu_device), (auto.use_gpu, auto.gpu_device));
        }
        // Prawdziwe karty tego komputera (na serwerze bez karty lista jest pusta).
        for (i, d) in gpus().iter().enumerate() {
            println!("{i}: {d:?}");
            assert_eq!(whisper_params(Some(&d.id)).gpu_device, i as i32);
        }
    }
}
