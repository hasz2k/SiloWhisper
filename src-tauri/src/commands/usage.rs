//! Licznik pełnych użyć funkcji Pro w wersji darmowej (plik `usage.json` w katalogu danych aplikacji).
//! Plik da się skasować; to akceptowane (kod jest otwarty, AGPL).

use anyhow::{anyhow, Result};
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

/// Limity wersji darmowej działają od 0.5.1, razem ze startem sprzedaży Pro.
pub const FREE_LIMITS_ENABLED: bool = true;
pub const FULL_USES: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Feature { Diarize, Summarize }
impl Feature {
    fn key(self) -> &'static str {
        match self {
            Feature::Diarize => "diarize",
            Feature::Summarize => "summarize",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grant { Full, Preview }

pub fn grant(pro: bool, enabled: bool, remaining: u32) -> Grant {
    if pro || !enabled || remaining > 0 {
        Grant::Full
    } else {
        Grant::Preview
    }
}

pub struct Usage { path: PathBuf }

impl Usage {
    pub fn at(path: PathBuf) -> Usage {
        Usage { path }
    }

    pub fn open(app: &AppHandle) -> Result<Usage> {
        let dir = app.path().app_data_dir()
            .map_err(|e| anyhow!("Brak katalogu danych aplikacji: {e}"))?
            .join("usage.json");
        Ok(Usage::at(dir))
    }

    fn read(&self) -> serde_json::Map<String, serde_json::Value> {
        let content = std::fs::read_to_string(&self.path)
            .unwrap_or_default();
        match serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&content) {
            Ok(map) => map,
            Err(_) => serde_json::Map::new(),
        }
    }

    pub fn used(&self, f: Feature) -> u32 {
        let key = f.key();
        let data = self.read();
        if let Some(val) = data.get(key) {
            if let Some(n) = val.as_u64() {
                return n.try_into().unwrap_or(0);
            }
        }
        0
    }

    pub fn remaining(&self, f: Feature) -> u32 {
        FULL_USES.saturating_sub(self.used(f))
    }

    pub fn consume(&self, f: Feature) -> Result<()> {
        let mut data = self.read();
        let key = f.key();
        let new_val = self.used(f).saturating_add(1);
        data.insert(key.to_string(), serde_json::Value::Number(new_val.into()));

        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp_path = self.path.with_extension("json.tmp");
        std::fs::write(&tmp_path, serde_json::to_string_pretty(&data)?)?;
        std::fs::rename(tmp_path, &self.path)?;
        Ok(())
    }
}

/// Pozostałe pełne użycia; bez licznika (np. brak katalogu danych) pełna pula, żeby błąd licznika
/// nigdy nie blokował transkrypcji ani asystenta.
pub fn remaining_in(usage: Option<&Usage>, f: Feature) -> u32 {
    usage.map_or(FULL_USES, |u| u.remaining(f))
}

/// Stan Pro dla interfejsu: licencja, czy limity działają i ile pełnych użyć zostało.
#[derive(Serialize)]
pub struct ProStatus {
    pub pro: bool,
    pub limits: bool,
    pub diarize_left: u32,
    pub summarize_left: u32,
}

#[tauri::command]
pub async fn pro_status(app: AppHandle) -> Result<ProStatus, String> {
    let usage = Usage::open(&app).map_err(|e| e.to_string())?;
    Ok(ProStatus {
        pro: super::license::current(&app).is_some(),
        limits: FREE_LIMITS_ENABLED,
        diarize_left: usage.remaining(Feature::Diarize),
        summarize_left: usage.remaining(Feature::Summarize),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_per_feature_and_survives_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let u = Usage::at(dir.path().join("usage.json"));
        assert_eq!(u.remaining(Feature::Diarize), 3);
        u.consume(Feature::Diarize).unwrap();
        let u = Usage::at(dir.path().join("usage.json"));
        assert_eq!((u.remaining(Feature::Diarize), u.remaining(Feature::Summarize)), (2, 3));
    }

    #[test]
    fn missing_directory_is_created_on_consume() {
        let dir = tempfile::tempdir().unwrap();
        let u = Usage::at(dir.path().join("nowy").join("usage.json"));
        u.consume(Feature::Summarize).unwrap();
        assert_eq!(u.remaining(Feature::Summarize), 2);
    }

    #[test]
    fn broken_or_hostile_file_means_fresh_counter() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("usage.json");
        for body in ["", "{", "[]", r#"{"diarize":-5}"#, r#"{"diarize":"x"}"#, r#"{"diarize":1.5}"#] {
            std::fs::write(&p, body).unwrap();
            assert_eq!(Usage::at(p.clone()).remaining(Feature::Diarize), 3, "{body}");
        }
        std::fs::write(&p, r#"{"diarize":4000000000}"#).unwrap();
        assert_eq!(Usage::at(p.clone()).remaining(Feature::Diarize), 0);
        Usage::at(p.clone()).consume(Feature::Diarize).unwrap();
        assert_eq!(Usage::at(p).remaining(Feature::Diarize), 0);
    }

    #[test]
    fn missing_counter_means_full_uses_left() {
        assert_eq!(remaining_in(None, Feature::Diarize), FULL_USES);
        let dir = tempfile::tempdir().unwrap();
        let u = Usage::at(dir.path().join("usage.json"));
        u.consume(Feature::Diarize).unwrap();
        assert_eq!(remaining_in(Some(&u), Feature::Diarize), 2);
    }

    /// Bez limitów licencja Pro nic by nie dawała, a strona je opisuje.
    #[test]
    fn released_version_has_free_limits() {
        assert!(FREE_LIMITS_ENABLED);
        assert_eq!(FULL_USES, 3);
    }

    #[test]
    fn grant_rules() {
        assert_eq!(grant(true, true, 0), Grant::Full);
        assert_eq!(grant(false, false, 0), Grant::Full);
        assert_eq!(grant(false, true, 1), Grant::Full);
        assert_eq!(grant(false, true, 0), Grant::Preview);
    }
}
