//! Narzędzie właściciela SiloWhisper do licencji Pro. Klucz prywatny NIGDY nie trafia do repozytorium.
//!
//!   silowhisper-license keygen                 tworzy ~/.silowhisper/license-signing.key (chmod 600)
//!                                              i wypisuje klucz publiczny (hex) do wpisania w aplikacji
//!   silowhisper-license pubkey                 wypisuje klucz publiczny istniejącego klucza
//!   silowhisper-license issue --name "Jan Kowalski" --email jan@example.com [--id SW-…]
//!                                              wypisuje licencję (jedna linia, do wysłania klientowi)
//!   silowhisper-license verify LICENCJA        sprawdza licencję kluczem publicznym z pliku klucza
//!
//! Format licencji: `SW1.<base64url(JSON)>.<base64url(podpis Ed25519 bajtów JSON)>`, base64 bez `=`.
//! JSON: {"v":1,"id":"…","name":"…","email":"…","edition":"pro","issued":"RRRR-MM-DD"}. Licencja dożywotnia.
//! Inna ścieżka klucza: zmienna SILOWHISPER_LICENSE_KEY.

use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use base64::Engine;
use ed25519_dalek::{Signer, SigningKey, VerifyingKey};
use rand_core::OsRng;
use std::path::PathBuf;

fn key_path() -> Result<PathBuf, String> {
    if let Some(p) = std::env::var_os("SILOWHISPER_LICENSE_KEY") {
        return Ok(PathBuf::from(p));
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).ok_or("brak katalogu domowego")?;
    Ok(PathBuf::from(home).join(".silowhisper").join("license-signing.key"))
}

fn load_key() -> Result<SigningKey, String> {
    let path = key_path()?;
    let text = std::fs::read_to_string(&path).map_err(|e| format!("nie można odczytać {}: {e}", path.display()))?;
    let bytes = hex_decode(text.trim()).ok_or("plik klucza uszkodzony (oczekiwano 64 znaków hex)")?;
    let arr: [u8; 32] = bytes.try_into().map_err(|_| "plik klucza uszkodzony (oczekiwano 32 bajtów)")?;
    Ok(SigningKey::from_bytes(&arr))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hex_decode(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

fn keygen() -> Result<(), String> {
    let path = key_path()?;
    if path.exists() {
        return Err(format!("{} już istnieje; nie nadpisuję (utrata klucza unieważnia wystawianie licencji)", path.display()));
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let key = SigningKey::generate(&mut OsRng);
    write_private(&path, &hex(&key.to_bytes()))?;
    eprintln!("Zapisano klucz prywatny: {} (zrób kopię zapasową!)", path.display());
    println!("{}", hex(key.verifying_key().as_bytes()));
    Ok(())
}

#[cfg(unix)]
fn write_private(path: &std::path::Path, text: &str) -> Result<(), String> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|e| e.to_string())?;
    f.write_all(text.as_bytes()).map_err(|e| e.to_string())
}

#[cfg(not(unix))]
fn write_private(path: &std::path::Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| e.to_string())
}

fn today() -> String {
    // Data UTC bez zależności od chrono (algorytm dni → data cywilna, H. Hinnant).
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0) as i64;
    let z = secs / 86_400 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

fn issue(name: &str, email: &str, id: Option<String>) -> Result<(), String> {
    if name.trim().is_empty() || email.trim().is_empty() {
        return Err("--name i --email nie mogą być puste".into());
    }
    let key = load_key()?;
    let issued = today();
    let id = id.unwrap_or_else(|| {
        let mut r = [0u8; 3];
        rand_core::RngCore::fill_bytes(&mut OsRng, &mut r);
        format!("SW-{}-{}", issued.replace('-', ""), hex(&r).to_uppercase())
    });
    let payload = serde_json::json!({
        "v": 1, "id": id, "name": name.trim(), "email": email.trim(), "edition": "pro", "issued": issued
    })
    .to_string();
    let sig = key.sign(payload.as_bytes());
    println!("SW1.{}.{}", B64.encode(payload.as_bytes()), B64.encode(sig.to_bytes()));
    Ok(())
}

fn verify(license: &str) -> Result<(), String> {
    let key = load_key()?;
    let pubkey: VerifyingKey = key.verifying_key();
    let mut parts = license.trim().split('.');
    let (Some("SW1"), Some(p), Some(s), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
        return Err("zły format licencji".into());
    };
    let payload = B64.decode(p).map_err(|_| "zły base64 danych")?;
    let sig = B64.decode(s).map_err(|_| "zły base64 podpisu")?;
    let sig: [u8; 64] = sig.try_into().map_err(|_| "podpis ma złą długość")?;
    pubkey
        .verify_strict(&payload, &ed25519_dalek::Signature::from_bytes(&sig))
        .map_err(|_| "PODPIS NIEPRAWIDŁOWY")?;
    println!("OK: {}", String::from_utf8_lossy(&payload));
    Ok(())
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("keygen") => keygen(),
        Some("pubkey") => {
            println!("{}", hex(load_key()?.verifying_key().as_bytes()));
            Ok(())
        }
        Some("issue") => {
            let (mut name, mut email, mut id) = (None, None, None);
            let mut it = args.iter().skip(1);
            while let Some(a) = it.next() {
                let v = it.next().cloned().ok_or(format!("brak wartości po {a}"))?;
                match a.as_str() {
                    "--name" => name = Some(v),
                    "--email" => email = Some(v),
                    "--id" => id = Some(v),
                    _ => return Err(format!("nieznany argument: {a}")),
                }
            }
            issue(&name.ok_or("brak --name")?, &email.ok_or("brak --email")?, id)
        }
        Some("verify") => verify(args.get(1).ok_or("podaj licencję")?),
        _ => Err("użycie: keygen | pubkey | issue --name N --email E [--id ID] | verify LICENCJA".into()),
    }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("silowhisper-license: {e}");
        std::process::exit(1);
    }
}
