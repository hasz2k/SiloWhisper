use std::path::Path;
use std::process::Command;
use tauri::{AppHandle, Manager};
use tauri_plugin_shell::ShellExt;

use crate::commands::summarize::{detect_ollama_model, llama_lib_dirs, llama_lib_env, SIDECAR_NAME};

fn run_cmd(bin: &str, args: &[&str]) -> String {
    Command::new(bin)
    .args(args)
    .output()
    .ok()
    .filter(|o| o.status.success())
    .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    .filter(|s| !s.is_empty())
    .unwrap_or_else(|| "brak / niedostępne".to_string())
}

/// Krótki opis komputera do logu: system, układ albo karty, rdzenie i RAM.
pub(crate) fn machine() -> String {
    let (os, chip) = if cfg!(target_os = "macos") {
        (format!("macOS {}", run_cmd("sw_vers", &["-productVersion"])), run_cmd("sysctl", &["-n", "machdep.cpu.brand_string"]))
    } else if cfg!(target_os = "windows") {
        (windows_info::os_version(), windows_info::gpus())
    } else {
        let gpus = crate::commands::devices::gpus().into_iter().map(|d| d.name).collect::<Vec<_>>().join(", ");
        (run_cmd("uname", &["-sr"]), gpus)
    };
    let cores = std::thread::available_parallelism().map_or(0, |n| n.get());
    format!("{os}, {chip}, rdzenie: {cores}, RAM: {:.0} GB", crate::commands::system::system_info().ram_gb)
}

/// Dane diagnostyczne Windows bez uruchamiania zewnętrznych programów
/// (rejestr, DXGI, WASAPI), więc nie mignie okno konsoli.
#[cfg(target_os = "windows")]
mod windows_info {
    use cpal::traits::{DeviceTrait, HostTrait};
    use windows::core::{w, PCWSTR};
    use windows::Win32::System::Registry::{
        RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
    };

    const CURRENT_VERSION: PCWSTR = w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");

    fn reg_string(name: PCWSTR) -> Option<String> {
        let mut buf = [0u16; 256];
        let mut size = (buf.len() * 2) as u32;
        // SAFETY: bufor i jego rozmiar w bajtach są poprawne przez całe wywołanie.
        let err = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                CURRENT_VERSION,
                name,
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        if err.is_err() {
            return None;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..len])).filter(|s| !s.is_empty())
    }

    fn reg_dword(name: PCWSTR) -> Option<u32> {
        let mut value = 0u32;
        let mut size = 4u32;
        // SAFETY: zapis 4 bajtów do lokalnej zmiennej u32.
        let err = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                CURRENT_VERSION,
                name,
                RRF_RT_REG_DWORD,
                None,
                Some((&mut value as *mut u32).cast()),
                Some(&mut size),
            )
        };
        err.is_ok().then_some(value)
    }

    /// Np. „Windows 10 Pro 22H2 (build 19045.6456)”.
    pub fn os_version() -> String {
        let build = reg_string(w!("CurrentBuildNumber"))
            .or_else(|| reg_string(w!("CurrentBuild")));
        let mut product = reg_string(w!("ProductName")).unwrap_or_else(|| "Windows".into());
        // Windows 11 nadal wpisuje w ProductName „Windows 10”; rozpoznajemy go po numerze buildu.
        if build.as_deref().and_then(|b| b.parse::<u32>().ok()).is_some_and(|b| b >= 22000) {
            product = product.replacen("Windows 10", "Windows 11", 1);
        }
        let mut out = product;
        if let Some(display) = reg_string(w!("DisplayVersion")) {
            out.push(' ');
            out.push_str(&display);
        }
        if let Some(build) = build {
            match reg_dword(w!("UBR")) {
                Some(ubr) => out.push_str(&format!(" (build {build}.{ubr})")),
                None => out.push_str(&format!(" (build {build})")),
            }
        }
        out
    }

    /// Karty graficzne z DXGI z własną pamięcią, np. „Radeon RX 5500 XT (8 GB VRAM)”.
    pub fn gpus() -> String {
        use windows::Win32::Graphics::Dxgi::{
            CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1,
        };
        // SAFETY: obiekty COM zwalniane automatycznie przez `windows`.
        let names: Vec<String> = unsafe {
            let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else {
                return "brak / niedostępne".to_string();
            };
            (0..)
                .map_while(|i| factory.EnumAdapters1(i).ok())
                .filter_map(|a| a.GetDesc1().ok())
                .filter(|d| d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0)
                .map(|d| {
                    let len = d.Description.iter().position(|&c| c == 0).unwrap_or(d.Description.len());
                    let name = String::from_utf16_lossy(&d.Description[..len]).trim().to_string();
                    let vram_mb = d.DedicatedVideoMemory as u64 / (1024 * 1024);
                    format!("{name} ({vram_mb} MB VRAM)")
                })
                .collect()
        };
        if names.is_empty() {
            "brak / niedostępne".to_string()
        } else {
            names.join(" | ")
        }
    }

    /// Domyślne urządzenia WASAPI (to samo API, którego używa nagrywanie).
    pub fn audio() -> String {
        let host = cpal::default_host();
        let name = |d: Option<cpal::Device>| {
            d.and_then(|d| d.description().ok().map(|x| x.name().to_string()))
                .unwrap_or_else(|| "brak".to_string())
        };
        format!(
            "WASAPI; wyjście: {}; mikrofon: {}",
            name(host.default_output_device()),
            name(host.default_input_device())
        )
    }
}

#[cfg(not(target_os = "windows"))]
mod windows_info {
    pub fn os_version() -> String {
        "n/d".to_string()
    }
    pub fn gpus() -> String {
        "n/d".to_string()
    }
    pub fn audio() -> String {
        "n/d".to_string()
    }
}

fn find_bin_models(dir: &Path) -> Vec<(String, u64)> {
    find_models_with_ext(dir, "bin")
}

fn find_models_with_ext(dir: &Path, ext: &str) -> Vec<(String, u64)> {
    std::fs::read_dir(dir)
    .ok()
    .into_iter()
    .flatten()
    .flatten()
    .filter_map(|entry| {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) == Some(ext) {
            let name = path.file_name()?.to_string_lossy().to_string();
            let size_mb = std::fs::metadata(&path).map(|m| m.len() / (1024 * 1024)).unwrap_or(0);
            Some((name, size_mb))
        } else {
            None
        }
    })
    .collect()
}

/// Wersja sidecara llama-server i urządzenia, które widzi (Vulkan/Metal/CPU).
async fn llama_server_info(app: &AppHandle) -> String {
    let lib_dirs = llama_lib_dirs(app);
    let build = |args: &[&str]| -> Result<_, String> {
        let mut cmd = app
            .shell()
            .sidecar(SIDECAR_NAME)
            .map_err(|e| format!("brak sidecara: {e}"))?
            .args(args);
        if let Some(first) = lib_dirs.first() {
            cmd = cmd.current_dir(first);
            for (key, value) in llama_lib_env(&lib_dirs).map_err(|e| e.to_string())? {
                cmd = cmd.env(key, value);
            }
        }
        Ok(cmd)
    };
    let run = |args: &'static [&'static str]| async move {
        let out = build(args)?.output().await.map_err(|e| format!("błąd uruchomienia: {e}"))?;
        // llama-server wypisuje informacje na stderr.
        Ok::<String, String>(format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ))
    };

    let version = match run(&["--version"]).await {
        Ok(text) => text
            .lines()
            .find(|l| l.starts_with("version:"))
            .map(|l| l.trim_start_matches("version:").trim().to_string())
            .unwrap_or_else(|| "nieznana".into()),
        Err(e) => return e,
    };
    let devices = match run(&["--list-devices"]).await {
        Ok(text) => {
            let list: Vec<String> = text
                .lines()
                .skip_while(|l| !l.starts_with("Available devices"))
                .skip(1)
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect();
            if list.is_empty() || list == ["(none)"] {
                "BRAK urządzeń (backendy ggml się nie załadowały)".to_string()
            } else {
                list.join(" | ")
            }
        }
        Err(e) => e,
    };
    format!(
        "{version}; biblioteki: {}; urządzenia: {devices}",
        if lib_dirs.is_empty() { "NIE ZNALEZIONO".to_string() } else { lib_dirs[0].display().to_string() }
    )
}

#[tauri::command]
pub async fn get_diagnostic_logs(app: AppHandle) -> Result<String, String> {
    let pkg = app.package_info();
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;

    let session_type = if cfg!(target_os = "macos") {
        "Aqua (Quartz)".to_string()
    } else if cfg!(target_os = "windows") {
        std::env::var("SESSIONNAME").unwrap_or_else(|_| "unknown".into())
    } else {
        std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "unknown".into())
    };

    let desktop = if cfg!(target_os = "macos") {
        "macOS Desktop".to_string()
    } else if cfg!(target_os = "windows") {
        "Windows Desktop".to_string()
    } else {
        std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "unknown".into())
    };

    let kernel = if cfg!(target_os = "linux") {
        run_cmd("uname", &["-srm"])
    } else if cfg!(target_os = "macos") {
        let ver = run_cmd("sw_vers", &["-productVersion"]);
        let build = run_cmd("sw_vers", &["-buildVersion"]);
        format!("macOS {} ({})", ver, build)
    } else {
        windows_info::os_version()
    };

    let gpu_info = if cfg!(target_os = "linux") {
        let lspci = run_cmd("lspci", &[]);
        lspci
        .lines()
        .filter(|l| {
            let low = l.to_lowercase();
            low.contains("vga") || low.contains("3d") || low.contains("display")
        })
        .collect::<Vec<_>>()
        .join(" | ")
    } else if cfg!(target_os = "macos") {
        let chip = run_cmd("sysctl", &["-n", "machdep.cpu.brand_string"]);
        format!("{} (Metal)", chip)
    } else {
        windows_info::gpus()
    };

    let audio_server = if cfg!(target_os = "linux") {
        run_cmd("pactl", &["info"])
        .lines()
        .find(|l| l.starts_with("Server Name:"))
        .unwrap_or("pactl niedostępny")
        .to_string()
    } else if cfg!(target_os = "macos") {
        "CoreAudio / ScreenCaptureKit".to_string()
    } else {
        windows_info::audio()
    };

    let model_status = match app.path().app_data_dir() {
        Ok(dir) => {
            let mut found = find_bin_models(&dir.join("models"));
            if found.is_empty() {
                found = find_bin_models(&dir);
            }
            if found.is_empty() {
                "brak pliku .bin w katalogu danych".to_string()
            } else {
                found
                .into_iter()
                .map(|(name, mb)| format!("{} ({} MB)", name, mb))
                .collect::<Vec<_>>()
                .join(", ")
            }
        }
        Err(e) => format!("błąd ścieżki: {e}"),
    };

    let llm_status = match app.path().app_data_dir() {
        Ok(dir) => {
            let found = find_models_with_ext(&dir.join("models"), "gguf");
            if found.is_empty() {
                "brak".to_string()
            } else {
                found
                    .into_iter()
                    .map(|(name, mb)| format!("{} ({} MB)", name, mb))
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        }
        Err(e) => format!("błąd ścieżki: {e}"),
    };

    let ollama_status = match detect_ollama_model().await {
        Some(model) => format!("działa, wybrany model: {model}"),
        None => "niedostępna (lub brak lokalnego modelu czatowego)".to_string(),
    };

    let llama_status = llama_server_info(&app).await;

    let report = format!(
        "=== SiloWhisper — Raport diagnostyczny ===\n\
Wersja aplikacji: {} v{}\n\
System / Arch: {} ({})\n\
Kernel / OS ver: {}\n\
Środowisko / Sesja: {} ({})\n\
GPU: {}\n\
Serwer audio: {}\n\
Model Whisper: {}\n\
Modele LLM (GGUF): {}\n\
Ollama: {}\n\
llama-server: {}\n",
pkg.name,
pkg.version,
os,
arch,
kernel,
desktop,
session_type,
if gpu_info.is_empty() { "nie wykryto" } else { &gpu_info },
    audio_server,
    model_status,
    llm_status,
    ollama_status,
    llama_status
    );

    Ok(report)
}
