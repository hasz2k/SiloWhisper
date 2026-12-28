//! Informacje o pamięci komputera i ocena, czy model się w niej zmieści.
//! Wynik jest szacunkiem — służy do podpowiedzi przy wyborze modelu, nie blokuje.

use serde::Serialize;

#[derive(Clone, Serialize, Debug)]
pub struct SystemInfo {
    /// Całkowita pamięć RAM w GB (0 = nie udało się odczytać).
    pub ram_gb: f32,
    /// Pamięć karty graficznej w GB, jeśli jest osobna karta i dało się ją odczytać.
    pub gpu_vram_gb: Option<f32>,
    /// Apple Silicon: GPU korzysta z tej samej pamięci co CPU.
    pub unified_memory: bool,
}

/// Ocena dopasowania modelu do komputera.
#[derive(Clone, Copy, Serialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Fit {
    /// Zmieści się z zapasem.
    Ok,
    /// Zadziała, ale na granicy pamięci albo wolniej (część na CPU).
    Tight,
    /// Za mało pamięci — prawdopodobnie nie zadziała albo zablokuje system.
    Insufficient,
    /// Nie udało się odczytać pamięci.
    Unknown,
}

const GB: f32 = 1024.0 * 1024.0 * 1024.0;

pub fn system_info() -> SystemInfo {
    SystemInfo {
        ram_gb: total_ram_bytes().map(|b| b as f32 / GB).unwrap_or(0.0),
        gpu_vram_gb: gpu_vram_bytes().map(|b| b as f32 / GB),
        unified_memory: cfg!(all(target_os = "macos", target_arch = "aarch64")),
    }
}

/// Czy model potrzebujący `need_gb` pamięci (wagi + kontekst) zmieści się w komputerze.
pub fn assess_fit(need_gb: f32, info: &SystemInfo) -> Fit {
    let ram = info.ram_gb;
    if ram <= 0.0 {
        return Fit::Unknown;
    }
    if info.unified_memory {
        // macOS oddaje GPU ok. 2/3 RAM; reszta musi zostać dla systemu i aplikacji.
        // Powyżej 0,7 komputer staje: Bielik 4.5B (6,05 GB) na M1 z 8 GB (2026-12-26).
        return if need_gb <= ram * 0.55 {
            Fit::Ok
        } else if need_gb <= ram * 0.7 {
            Fit::Tight
        } else {
            Fit::Insufficient
        };
    }
    if let Some(vram) = info.gpu_vram_gb {
        if need_gb <= vram * 0.95 {
            return Fit::Ok;
        }
        // Nadmiar trafia do RAM (sterownik lub CPU) — działa, ale wolniej.
        // Zmierzone: Bielik 11B (~9,4 GB) na 8 GB VRAM + 16 GB RAM działa.
        return if need_gb <= vram * 0.95 + ram * 0.35 { Fit::Tight } else { Fit::Insufficient };
    }
    // Brak osobnej karty (lub nieznana): model siedzi w RAM.
    if need_gb <= ram * 0.5 {
        Fit::Ok
    } else if need_gb <= ram * 0.75 {
        Fit::Tight
    } else {
        Fit::Insufficient
    }
}

/// Pamięć przy wyborze modelu AI: komputer i to, co działa obok (Whisper przy napisach na żywo).
pub struct Memory {
    pub info: SystemInfo,
    pub extra_gb: f32,
}

impl Memory {
    /// Model mieści się razem z resztą. Mały model, który sam mieści się z zapasem, przechodzi zawsze.
    pub fn fits(&self, need_gb: f32) -> bool {
        assess_fit(need_gb + self.extra_gb, &self.info) != Fit::Insufficient || assess_fit(need_gb, &self.info) == Fit::Ok
    }

    /// Na Macu z układem Apple za duży model zatrzymuje cały komputer, więc nie wczytujemy go nawet na życzenie.
    /// Gdzie indziej nadmiar trafia do RAM i działa, tylko wolniej.
    pub fn may_load(&self, need_gb: f32) -> bool {
        self.fits(need_gb) || !self.info.unified_memory
    }
}

#[tauri::command]
pub fn get_system_info() -> SystemInfo {
    system_info()
}

#[cfg(target_os = "linux")]
fn total_ram_bytes() -> Option<u64> {
    let meminfo = std::fs::read_to_string("/proc/meminfo").ok()?;
    let kb: u64 = meminfo
        .lines()
        .find_map(|l| l.strip_prefix("MemTotal:"))?
        .trim()
        .trim_end_matches("kB")
        .trim()
        .parse()
        .ok()?;
    Some(kb * 1024)
}

#[cfg(target_os = "macos")]
fn total_ram_bytes() -> Option<u64> {
    let mut size: u64 = 0;
    let mut len = std::mem::size_of::<u64>();
    let name = c"hw.memsize";
    // SAFETY: bufor i jego długość odpowiadają typowi hw.memsize (uint64).
    let rc = unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            &mut size as *mut u64 as *mut libc::c_void,
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    (rc == 0 && size > 0).then_some(size)
}

#[cfg(target_os = "windows")]
fn total_ram_bytes() -> Option<u64> {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: struktura jest poprawna, a dwLength zawiera jej rozmiar.
    unsafe { GlobalMemoryStatusEx(&mut status) }.ok()?;
    (status.ullTotalPhys > 0).then_some(status.ullTotalPhys)
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn total_ram_bytes() -> Option<u64> {
    None
}

/// Największa pamięć VRAM osobnej karty: AMD (sysfs) lub NVIDIA (nvidia-smi).
#[cfg(target_os = "linux")]
fn gpu_vram_bytes() -> Option<u64> {
    let amd = std::fs::read_dir("/sys/class/drm")
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| std::fs::read_to_string(e.path().join("device/mem_info_vram_total")).ok())
        .filter_map(|s| s.trim().parse::<u64>().ok())
        // Zintegrowane GPU AMD zgłaszają mały „VRAM” wycięty z RAM — pomijamy.
        .filter(|&b| b >= 2 * 1024 * 1024 * 1024)
        .max();
    let nvidia = std::process::Command::new("nvidia-smi")
        .args(["--query-gpu=memory.total", "--format=csv,noheader,nounits"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .filter_map(|l| l.trim().parse::<u64>().ok())
                .max()
        })
        .map(|mib| mib * 1024 * 1024);
    amd.max(nvidia)
}

/// Największa pamięć VRAM osobnej karty zgłaszana przez DXGI.
#[cfg(target_os = "windows")]
fn gpu_vram_bytes() -> Option<u64> {
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1,
    };
    // SAFETY: fabryka i karty to obiekty COM zwalniane automatycznie przez `windows`.
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        (0..)
            .map_while(|i| factory.EnumAdapters1(i).ok())
            .filter_map(|a| a.GetDesc1().ok())
            .filter(|d| d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0)
            .map(|d| d.DedicatedVideoMemory as u64)
            // Zintegrowane GPU zgłaszają mały „VRAM” wycięty z RAM — pomijamy.
            .filter(|&b| b >= 2 * 1024 * 1024 * 1024)
            .max()
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn gpu_vram_bytes() -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mac(ram: f32) -> SystemInfo {
        SystemInfo { ram_gb: ram, gpu_vram_gb: None, unified_memory: true }
    }

    #[test]
    fn mac_8gb_fits_small_models_only() {
        let m = mac(8.0);
        assert_eq!(assess_fit(3.0, &m), Fit::Ok); // Qwen 2.5 3B
        assert_eq!(assess_fit(5.6, &m), Fit::Tight); // Qwen 2.5 7B
        assert_eq!(assess_fit(9.4, &m), Fit::Insufficient); // Bielik 11B
    }

    #[test]
    fn mac_16gb_runs_7b_and_bielik_is_tight() {
        let m = mac(16.0);
        assert_eq!(assess_fit(5.6, &m), Fit::Ok);
        assert_eq!(assess_fit(9.4, &m), Fit::Tight);
        assert_eq!(assess_fit(9.4, &mac(24.0)), Fit::Ok);
    }

    #[test]
    fn linux_8gb_vram_matches_measurements() {
        // RX 5500 XT 8 GB + 16 GB RAM: Qwen 7B w całości na GPU, Bielik 11B częściowo w RAM.
        let pc = SystemInfo { ram_gb: 15.5, gpu_vram_gb: Some(8.0), unified_memory: false };
        assert_eq!(assess_fit(5.6, &pc), Fit::Ok);
        assert_eq!(assess_fit(9.4, &pc), Fit::Tight);
        assert_eq!(assess_fit(14.0, &pc), Fit::Insufficient);
    }

    #[test]
    fn bielik_does_not_fit_8gb_mac() {
        assert_eq!(assess_fit(6200.0 / 1024.0, &mac(8.0)), Fit::Insufficient);
        let live = |ram| Memory { info: mac(ram), extra_gb: 2400.0 / 1024.0 };
        let (qwen3, qwen7, bielik) = (3000.0 / 1024.0, 5600.0 / 1024.0, 6200.0 / 1024.0);
        assert!(live(8.0).may_load(qwen3));
        assert!(!live(8.0).may_load(qwen7)); // sam się mieści, z Whisperem Medium już nie
        assert!(!live(8.0).may_load(bielik));
        assert!(live(16.0).may_load(bielik));
        // Poza Makiem wybór użytkownika zostaje, automat i tak woli model, który się mieści.
        let pc = Memory { info: SystemInfo { ram_gb: 7.7, gpu_vram_gb: None, unified_memory: false }, extra_gb: 2.3 };
        assert!(!pc.fits(bielik) && pc.may_load(bielik) && pc.fits(qwen3));
    }

    #[test]
    fn unknown_ram_is_unknown() {
        let none = SystemInfo { ram_gb: 0.0, gpu_vram_gb: None, unified_memory: false };
        assert_eq!(assess_fit(1.0, &none), Fit::Unknown);
    }

    #[test]
    fn reads_real_ram_on_supported_platforms() {
        if cfg!(any(target_os = "linux", target_os = "macos", target_os = "windows")) {
            assert!(system_info().ram_gb > 0.5);
        }
    }
}
