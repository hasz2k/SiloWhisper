//! Licencja Pro: klucz `SW1.<base64url(JSON)>.<base64url(podpis Ed25519)>` wystawiany narzędziem
//! `tools/license` (klucz prywatny tylko u właściciela). Sprawdzanie offline, bez przypięcia do komputera.
//! Licencja dożywotnia; plik `license.txt` w katalogu danych aplikacji.

use anyhow::{anyhow, Result};
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use base64::Engine;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

/// Klucze publiczne licencji (hex, 32 bajty): właściciel (`tools/license keygen`) i sklep live.
/// Klucze prywatne są tylko u właściciela i w sekretach automatu sklepu.
pub const PUBLIC_KEYS_HEX: &[&str] = &[
    // Właściciel (silowhisper-license, ~/.silowhisper/license-signing.key).
    "6910e90db555f0dfd5842582042bca59db11182ed23960d66eeb2e5976957213",
    // Sklep live (automat kluczy, ~/.silowhisper/shop-signing.key, utworzony 2026-12-15).
    "0058c3972ca081f601269fcee77fd2d67361643b59e2dd8dac591ecd9770cd82",
];

/// Klucz testowy sklepu (sandbox Paddle): tylko w buildach deweloperskich, wydanie go nie przyjmuje.
const TEST_SHOP_KEY_HEX: &str = "3ec7e18307ee54e30da346a172501672da3ddc6b30dba6ab9a008bbde9044048";

/// Dane licencji (to, co widzi użytkownik).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LicenseInfo {
    pub id: String,
    pub name: String,
    pub email: String,
    pub issued: String,
}

#[derive(Deserialize)]
struct Payload {
    v: u32,
    id: String,
    name: String,
    email: String,
    edition: String,
    issued: String,
}

/// Klucz publiczny z hex; `None`, gdy uszkodzony.
pub fn key_from_hex(hex: &str) -> Option<VerifyingKey> {
    if hex.len() != 64 {
        return None;
    }
    let bytes: Vec<u8> = (0..64)
        .step_by(2)
        .map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok())
        .collect::<Option<_>>()?;
    VerifyingKey::from_bytes(&bytes.try_into().ok()?).ok()
}

/// Długość podpisu Ed25519 (64 bajty) w base64url bez dopełnienia.
const SIGNATURE_B64_LEN: usize = 86;

/// Wszystkie przyjmowane klucze; uszkodzone pomija. Klucz testowy sklepu tylko w buildzie deweloperskim.
pub fn public_keys() -> Vec<VerifyingKey> {
    keys_for(cfg!(debug_assertions))
}

/// Klucze wydania (`PUBLIC_KEYS_HEX`), a przy `with_test_shop` także klucz testowy sklepu.
fn keys_for(with_test_shop: bool) -> Vec<VerifyingKey> {
    let mut hexes: Vec<&str> = PUBLIC_KEYS_HEX.to_vec();
    if with_test_shop {
        hexes.push(TEST_SHOP_KEY_HEX);
    }
    hexes.into_iter().filter_map(key_from_hex).collect()
}

/// Klucz z wklejonego tekstu: bez białych znaków (także w środku), a gdy jest w nim `SW1.`,
/// tylko sam klucz (np. wklejony razem z treścią maila).
pub fn clean(text: &str) -> String {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let Some(start) = compact.find("SW1.") else { return compact };
    let is_b64 = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let rest = &compact[start + 4..];
    let payload_len = rest.find(|c: char| !is_b64(c)).unwrap_or(rest.len());
    // Podpis Ed25519 (64 bajty) to zawsze 86 znaków base64url, więc tekst sklejony za kluczem odpada.
    let sig_start = start + 4 + payload_len + 1;
    let end = if rest[payload_len..].starts_with('.') {
        let sig = &compact[sig_start..];
        let sig_len = sig.find(|c: char| !is_b64(c)).unwrap_or(sig.len()).min(SIGNATURE_B64_LEN);
        sig_start + sig_len
    } else {
        start + 4 + payload_len
    };
    compact[start..end].to_string()
}

/// Sprawdza licencję każdym kluczem po kolei; pierwszy, który ją przyjmuje, wygrywa.
pub fn verify_any(text: &str, keys: &[VerifyingKey]) -> Result<LicenseInfo> {
    let mut last = anyhow!("Ta wersja aplikacji nie ma klucza licencji.");
    for key in keys {
        match verify(text, key) {
            Ok(info) => return Ok(info),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Sprawdza licencję: format, podpis i dane. Zwraca dane albo błąd z opisem po polsku.
pub fn verify(text: &str, key: &VerifyingKey) -> Result<LicenseInfo> {
    let mut parts = text.trim().split('.');
    let (Some("SW1"), Some(p), Some(s), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else { return Err(anyhow!("Nieprawidłowy format licencji")) };
    let payload = B64.decode(p).map_err(|_| anyhow!("Nieprawidłowy format licencji"))?;
    let sig = B64.decode(s).map_err(|_| anyhow!("Nieprawidłowy format licencji"))?;
    let sig: [u8; 64] = sig.try_into().map_err(|_| anyhow!("Nieprawidłowy podpis licencji"))?;
    key.verify_strict(&payload, &Signature::from_bytes(&sig)).map_err(|_| anyhow!("Nieprawidłowy podpis licencji"))?;
    let data: Payload = serde_json::from_slice(&payload).map_err(|_| anyhow!("Uszkodzone dane licencji"))?;
    if data.v != 1 || data.edition != "pro" { return Err(anyhow!("Nieobsługiwany rodzaj licencji")) };
    Ok(LicenseInfo { id: data.id, name: data.name, email: data.email, issued: data.issued })
}

fn license_path(app: &AppHandle) -> Result<PathBuf> {
    let dir = app.path().app_data_dir().map_err(|e| anyhow!("Brak katalogu danych aplikacji: {e}"))?;
    Ok(dir.join("license.txt"))
}

/// Aktywna licencja: zapisany plik z poprawnym podpisem. Brak pliku albo błąd: `None` (wersja darmowa).
pub fn current(app: &AppHandle) -> Option<LicenseInfo> {
    let text = std::fs::read_to_string(license_path(app).ok()?).ok()?;
    verify_any(&clean(&text), &public_keys()).ok()
}

#[tauri::command]
pub async fn license_status(app: AppHandle) -> Result<Option<LicenseInfo>, String> {
    Ok(current(&app))
}

#[tauri::command]
pub async fn license_activate(app: AppHandle, text: String) -> Result<LicenseInfo, String> {
    let text = clean(&text);
    let info = verify_any(&text, &public_keys()).map_err(|e| e.to_string())?;
    let path = license_path(&app).map_err(|e| e.to_string())?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Nie można utworzyć katalogu: {e}"))?;
    }
    std::fs::write(&path, text.trim()).map_err(|e| format!("Nie można zapisać licencji: {e}"))?;
    Ok(info)
}

#[tauri::command]
pub async fn license_remove(app: AppHandle) -> Result<(), String> {
    let path = license_path(&app).map_err(|e| e.to_string())?;
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("Nie można usunąć licencji: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn signing() -> SigningKey {
        SigningKey::from_bytes(&[7u8; 32])
    }

    fn make(payload: &str, key: &SigningKey) -> String {
        let sig = key.sign(payload.as_bytes());
        format!("SW1.{}.{}", B64.encode(payload), B64.encode(sig.to_bytes()))
    }

    const OK: &str = r#"{"edition":"pro","email":"jan@example.com","id":"SW-1","issued":"2026-12-11","name":"Jan Kowalski","v":1}"#;

    #[test]
    fn accepts_valid_license_with_whitespace() {
        let k = signing();
        let info = verify(&format!("  {}\n", make(OK, &k)), &k.verifying_key()).unwrap();
        assert_eq!(info.name, "Jan Kowalski");
        assert_eq!(info.email, "jan@example.com");
        assert_eq!(info.id, "SW-1");
        assert_eq!(info.issued, "2026-12-11");
    }

    #[test]
    fn rejects_tampering_wrong_key_and_bad_format() {
        let k = signing();
        let pk = k.verifying_key();
        let good = make(OK, &k);
        let parts: Vec<&str> = good.split('.').collect();
        // Zmienione dane przy starym podpisie.
        let forged = format!("SW1.{}.{}", B64.encode(OK.replace("Jan", "Ola")), parts[2]);
        assert!(verify(&forged, &pk).is_err());
        // Podpis innym kluczem.
        let other = SigningKey::from_bytes(&[9u8; 32]);
        assert!(verify(&make(OK, &other), &pk).is_err());
        // Format.
        for bad in ["", "SW1", "SW1.a", "SW2.a.b", &format!("{good}.x"), &good.replacen("SW1", "sw1", 1), "SW1.!!.??"] {
            assert!(verify(bad, &pk).is_err(), "{bad}");
        }
        // Podpis za krótki.
        assert!(verify(&format!("SW1.{}.{}", parts[1], B64.encode([1u8; 10])), &pk).is_err());
    }

    #[test]
    fn rejects_wrong_version_edition_or_missing_fields() {
        let k = signing();
        let pk = k.verifying_key();
        for p in [
            OK.replace(r#""v":1"#, r#""v":2"#),
            OK.replace(r#""edition":"pro""#, r#""edition":"free""#),
            OK.replace(r#""name":"Jan Kowalski","#, ""),
            "not json".to_string(),
        ] {
            assert!(verify(&make(&p, &k), &pk).is_err(), "{p}");
        }
    }

    /// Licencja z narzędzia `tools/license` (klucz testowy, nie właściciela): formaty muszą się zgadzać.
    #[test]
    fn accepts_license_from_owner_tool() {
        let bytes: Vec<u8> = (0..64).step_by(2).map(|i| u8::from_str_radix(&"b28ea071be53fbeda1d33f2c1dd1b8d5f68e976201cb9cf6ed7c2e8738ba4f88"[i..i + 2], 16).unwrap()).collect();
        let pk = VerifyingKey::from_bytes(&bytes.try_into().unwrap()).unwrap();
        let info = verify("SW1.eyJlZGl0aW9uIjoicHJvIiwiZW1haWwiOiJqYW5AZXhhbXBsZS5jb20iLCJpZCI6IlNXLTIwMjYxMjExLTM3NkJFNyIsImlzc3VlZCI6IjIwMjYtMTItMTEiLCJuYW1lIjoiSmFuIEtvd2Fsc2tpIiwidiI6MX0.mqDvyQ_ERAhQwHuL9MeSDEP3wz0HVmGgfiWy4A-KrevPkbBHmjrNI0cbMrcFjNtGZGusm3A2y5kakCSavmbJAg", &pk).unwrap();
        assert_eq!(info.name, "Jan Kowalski");
    }

    #[test]
    fn embedded_public_keys_are_valid() {
        let keys = public_keys();
        assert!(keys.len() >= PUBLIC_KEYS_HEX.len());
        assert!(PUBLIC_KEYS_HEX.iter().all(|h| key_from_hex(h).is_some()));
    }

    #[test]
    fn accepts_license_signed_by_any_listed_key() {
        let (a, b) = (signing(), SigningKey::from_bytes(&[9u8; 32]));
        let keys = [a.verifying_key(), b.verifying_key()];
        assert!(verify_any(&make(OK, &b), &keys).is_ok());
        assert!(verify_any(&make(OK, &a), &keys[1..]).is_err());
        assert!(verify_any(&make(OK, &a), &[]).is_err());
    }

    #[test]
    fn clean_removes_whitespace_inside_and_finds_key_in_mail_text() {
        let k = signing();
        let lic = make(OK, &k);
        let (head, tail) = lic.split_at(40);
        let pasted = format!("Twój klucz:\n\n{head}\n {tail}\n\nPozdrawiamy");
        assert_eq!(clean(&pasted), lic);
        assert_eq!(clean(&format!("\t{lic}\r\n")), lic);
        assert_eq!(clean(" abc \n"), "abc");
    }

    #[test]
    fn release_accepts_owner_and_live_shop_keys() {
        let live_shop = key_from_hex("0058c3972ca081f601269fcee77fd2d67361643b59e2dd8dac591ecd9770cd82").unwrap();
        let owner = key_from_hex("6910e90db555f0dfd5842582042bca59db11182ed23960d66eeb2e5976957213").unwrap();
        let release = keys_for(false);
        assert!(release.contains(&live_shop) && release.contains(&owner));
    }

    /// Licencja z pliku przez listę kluczy wydania. Uruchom:
    /// SILOWHISPER_TEST_LICENSE=plik cargo test env_license_verifies_with_release_keys -- --ignored
    #[test]
    #[ignore]
    fn env_license_verifies_with_release_keys() {
        let path = std::env::var("SILOWHISPER_TEST_LICENSE").expect("SILOWHISPER_TEST_LICENSE");
        let text = std::fs::read_to_string(path).unwrap();
        let info = verify_any(&clean(&text), &keys_for(false)).expect("licencja odrzucona przez klucze wydania");
        eprintln!("OK: {}", info.id);
    }

    #[test]
    fn release_keys_exclude_test_shop_key_and_dev_keys_include_it() {
        let test_key = key_from_hex("3ec7e18307ee54e30da346a172501672da3ddc6b30dba6ab9a008bbde9044048").unwrap();
        assert!(!keys_for(false).contains(&test_key));
        assert_eq!(keys_for(false).len(), PUBLIC_KEYS_HEX.len());
        assert!(keys_for(true).contains(&test_key));
    }

    #[test]
    fn release_key_list_has_no_test_shop_key() {
        assert!(!PUBLIC_KEYS_HEX.contains(&"3ec7e18307ee54e30da346a172501672da3ddc6b30dba6ab9a008bbde9044048"));
        assert!(PUBLIC_KEYS_HEX.contains(&"6910e90db555f0dfd5842582042bca59db11182ed23960d66eeb2e5976957213"));
    }
}
