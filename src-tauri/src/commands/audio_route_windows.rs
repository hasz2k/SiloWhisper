//! Przełączanie domyślnego wyjścia Windows na czas nagrywania mieszanego ze słuchawkami Bluetooth.
//!
//! Słuchawki Bluetooth nie grają naraz w trybie stereo (A2DP) i z mikrofonem (HFP). Gdy otwieramy ich mikrofon,
//! Windows wycisza wyjście „Słuchawki (… Stereo)”: dźwięk dalej się nagrywa, ale użytkownik go nie słyszy.
//! Dlatego na czas nagrania ustawiamy domyślnym wyjściem „Zestaw słuchawkowy (…)” tych samych słuchawek,
//! a po zatrzymaniu przywracamy poprzednie. To samo robi Linux (`capture_linux.rs`).
//!
//! Słuchawki rozpoznajemy bez nazw producentów: wejście i wyjścia jednego urządzenia mają wspólny
//! `PKEY_Device_ContainerId`, a wyjście zestawu słuchawkowego ma typ `Headset` (stereo: `Headphones`).
//! Domyślne wyjście ustawia nieudokumentowany interfejs `IPolicyConfig` (ten sam co w SoundSwitch i EarTrumpet).
use std::ffi::c_void;
use windows::core::{Interface, GUID, HRESULT, PCWSTR, PWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_ContainerId;
use windows::Win32::Media::Audio::{
    eCapture, eCommunications, eConsole, eMultimedia, eRender, ERole, Headset, IMMDevice,
    IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE, PKEY_AudioEndpoint_FormFactor,
};
use windows::Win32::System::Com::StructuredStorage::{PropVariantToGUID, PropVariantToUInt32};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED, STGM_READ,
};

const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
const IID_POLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);

/// Tablica metod `IPolicyConfig`: 3 metody `IUnknown`, 10 nieużywanych, potem `SetDefaultEndpoint`.
#[repr(C)]
struct PolicyConfigVtbl {
    _unknown_and_unused: [usize; 13],
    set_default_endpoint: unsafe extern "system" fn(*mut c_void, PCWSTR, ERole) -> HRESULT,
}

const ROLES: [ERole; 3] = [eConsole, eMultimedia, eCommunications];

/// Poprzednie domyślne wyjścia (dla każdej roli), przywracane przez `restore`.
pub struct Switched {
    previous: Vec<(ERole, String)>,
}

/// Uruchamia `f` w osobnym wątku z własnym COM, więc nie zależy od stanu COM wątku wołającego.
fn with_com<T: Send + 'static>(f: impl FnOnce() -> windows::core::Result<T> + Send + 'static) -> Result<T, String> {
    std::thread::spawn(move || unsafe {
        let init = CoInitializeEx(None, COINIT_MULTITHREADED);
        let result = f();
        if init.is_ok() {
            CoUninitialize();
        }
        result
    })
    .join()
    .map_err(|_| "wątek audio zakończył się błędem".to_string())?
    .map_err(|e| e.to_string())
}

fn device_id(device: &IMMDevice) -> windows::core::Result<String> {
    unsafe {
        let raw: PWSTR = device.GetId()?;
        let id = raw.to_string().unwrap_or_default();
        CoTaskMemFree(Some(raw.0 as *const c_void));
        Ok(id)
    }
}

fn container_id(device: &IMMDevice) -> Option<GUID> {
    unsafe {
        let store = device.OpenPropertyStore(STGM_READ).ok()?;
        let value = store.GetValue(&PKEY_Device_ContainerId).ok()?;
        PropVariantToGUID(&value).ok()
    }
}

fn form_factor(device: &IMMDevice) -> Option<u32> {
    unsafe {
        let store = device.OpenPropertyStore(STGM_READ).ok()?;
        let value = store.GetValue(&PKEY_AudioEndpoint_FormFactor).ok()?;
        PropVariantToUInt32(&value).ok()
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn set_default(endpoint_id: &str, role: ERole) -> windows::core::Result<()> {
    unsafe {
        let unknown: windows::core::IUnknown = CoCreateInstance(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL)?;
        let mut policy: *mut c_void = std::ptr::null_mut();
        unknown.query(&IID_POLICY_CONFIG, &mut policy).ok()?;
        // `query` zwiększył licznik odwołań; `from_raw` go zmniejszy przy końcu funkcji.
        let _owned = windows::core::IUnknown::from_raw(policy);
        let vtbl = &**(policy as *mut *const PolicyConfigVtbl);
        let id = wide(endpoint_id);
        (vtbl.set_default_endpoint)(policy, PCWSTR(id.as_ptr()), role).ok()
    }
}

/// Jeśli `mic_id` to mikrofon zestawu słuchawkowego, a dźwięk systemowy (`system_id` albo domyślne wyjście)
/// gra na tych samych słuchawkach, ustawia ich wyjście „zestaw słuchawkowy” jako domyślne.
/// Zwraca identyfikator tego wyjścia (do nagrania) i dane do przywrócenia; `None`, gdy nic nie zmieniono.
/// Identyfikatory to identyfikatory punktów końcowych WASAPI (te same, które cpal ma w `DeviceId`).
pub fn switch_to_headset(mic_id: Option<String>, system_id: Option<String>) -> Result<Option<(String, Switched)>, String> {
    with_com(move || unsafe {
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let mic = match &mic_id {
            Some(id) => enumerator.GetDevice(PCWSTR(wide(id).as_ptr()))?,
            None => enumerator.GetDefaultAudioEndpoint(eCapture, eConsole)?,
        };
        // Wbudowane i wirtualne urządzenia mają często wspólny „pusty” identyfikator: takich nie łączymy.
        let Some(container) = container_id(&mic).filter(|c| !is_shared_container(c)) else {
            return Ok(None);
        };

        let system = match &system_id {
            Some(id) => enumerator.GetDevice(PCWSTR(wide(id).as_ptr()))?,
            None => enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?,
        };
        // Dźwięk systemowy gra gdzie indziej (np. na głośnikach): nic nie przełączamy.
        if container_id(&system) != Some(container) {
            return Ok(None);
        }

        let outputs = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let mut headset = None;
        for i in 0..outputs.GetCount()? {
            let device = outputs.Item(i)?;
            if container_id(&device) == Some(container) && form_factor(&device) == Some(Headset.0 as u32) {
                headset = Some(device_id(&device)?);
                break;
            }
        }
        let Some(headset) = headset else { return Ok(None) };

        let mut previous = Vec::new();
        for role in ROLES {
            if let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, role) {
                previous.push((role, device_id(&device)?));
            }
        }
        if previous.iter().all(|(_, id)| *id == headset) {
            // Już jest domyślne: nagrywamy je, nie ma czego przywracać.
            return Ok(Some((headset, Switched { previous: Vec::new() })));
        }
        for role in ROLES {
            if let Err(e) = set_default(&headset, role) {
                // Część ról mogła już się przełączyć: cofamy je, zanim zgłosimy błąd.
                for (role, id) in &previous {
                    let _ = set_default(id, *role);
                }
                return Err(e);
            }
        }
        Ok(Some((headset, Switched { previous })))
    })
}

/// Identyfikator wspólny dla urządzeń wbudowanych lub bez własnego kontenera (zera albo same F w ostatniej części).
fn is_shared_container(c: &GUID) -> bool {
    *c == GUID::zeroed() || *c == GUID::from_u128(0x00000000_0000_0000_ffff_ffffffffffff)
}

impl Switched {
    /// Przywraca domyślne wyjścia sprzed nagrania. Błędy tylko do logu: nagranie i tak jest gotowe.
    pub fn restore(self) {
        if self.previous.is_empty() {
            return;
        }
        let result = with_com(move || {
            for (role, id) in &self.previous {
                set_default(id, *role)?;
            }
            Ok(())
        });
        if let Err(e) = result {
            eprintln!("[capture] nie przywrócono domyślnego wyjścia: {e}");
        }
    }
}
