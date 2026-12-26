use anyhow::{anyhow, Result};
use futures_util::StreamExt;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

use crate::commands::system::{assess_fit, system_info, Fit};

/// Plik GGML Whispera zaczyna się od GGML_FILE_MAGIC (0x67676d6c) zapisanego little-endian.
const GGML_MAGIC_BYTES: [u8; 4] = *b"lmgg";
/// Plik GGUF (modele LLM dla llama.cpp) zaczyna się od ASCII "GGUF".
const GGUF_MAGIC_BYTES: [u8; 4] = *b"GGUF";

const MODEL_BASE_URL: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ModelKind {
    Whisper,
    Llm,
    /// Modele ONNX (sherpa-onnx): diaryzacja i Parakeet.
    Onnx,
    /// Plik tekstowy modelu (lista tokenów): bez nagłówka, sprawdzamy rozmiar i sumę kontrolną.
    Text,
}

pub struct ModelSpec {
    pub id: &'static str,
    pub kind: ModelKind,
    /// Katalog `resolve/main` repozytorium na Hugging Face.
    pub base_url: &'static str,
    pub name: &'static str,
    pub filename: &'static str,
    /// Nazwa pliku na serwerze, gdy inna niż `filename` (np. ogólne `model.onnx`).
    pub remote_filename: Option<&'static str>,
    /// Dokładny rozmiar pliku w bajtach (metadane LFS z Hugging Face).
    pub size_bytes: u64,
    /// SHA-256 pliku (oid LFS z Hugging Face).
    pub sha256: &'static str,
    /// Szacowana pamięć w trakcie pracy (wagi + kontekst/bufory), w MB.
    /// LLM: przy kontekście sidecara 12k (zmierzone na Vulkanie).
    pub memory_mb: u32,
}

impl ModelSpec {
    pub fn url(&self) -> String {
        format!("{}/{}", self.base_url, self.remote_filename.unwrap_or(self.filename))
    }

    pub fn approx_size_mb(&self) -> u64 {
        self.size_bytes / (1024 * 1024)
    }

    pub fn memory_gb(&self) -> f32 {
        self.memory_mb as f32 / 1024.0
    }
}

pub const AVAILABLE_MODELS: &[ModelSpec] = &[
    ModelSpec {
        id: "tiny",
        kind: ModelKind::Whisper,
        base_url: MODEL_BASE_URL,
        name: "Whisper Tiny",
        filename: "ggml-tiny.bin",
        remote_filename: None,
        size_bytes: 77_691_713,
        sha256: "be07e048e1e599ad46341c8d2a135645097a538221678b7acdd1b1919c6e1b21",
        memory_mb: 500,
    },
    ModelSpec {
        id: "base",
        kind: ModelKind::Whisper,
        base_url: MODEL_BASE_URL,
        name: "Whisper Base",
        filename: "ggml-base.bin",
        remote_filename: None,
        size_bytes: 147_951_465,
        sha256: "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe",
        memory_mb: 700,
    },
    ModelSpec {
        id: "small",
        kind: ModelKind::Whisper,
        base_url: MODEL_BASE_URL,
        name: "Whisper Small",
        filename: "ggml-small.bin",
        remote_filename: None,
        size_bytes: 487_601_967,
        sha256: "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b",
        memory_mb: 1200,
    },
    ModelSpec {
        id: "medium",
        kind: ModelKind::Whisper,
        base_url: MODEL_BASE_URL,
        name: "Whisper Medium",
        filename: "ggml-medium.bin",
        remote_filename: None,
        size_bytes: 1_533_763_059,
        sha256: "6c14d5adee5f86394037b4e4e8b59f1673b6cee10e3cf0b11bbdbee79c156208",
        memory_mb: 2400,
    },
    ModelSpec {
        id: "large-v3-turbo",
        kind: ModelKind::Whisper,
        base_url: MODEL_BASE_URL,
        name: "Whisper Large v3 Turbo",
        filename: "ggml-large-v3-turbo.bin",
        remote_filename: None,
        size_bytes: 1_624_555_275,
        sha256: "1fc70f774d38eb169993ac391eea357ef47c88757ef72ee5943879b7e8e2bc69",
        memory_mb: 2400,
    },
];

pub const AVAILABLE_LLM_MODELS: &[ModelSpec] = &[
    ModelSpec {
        id: "qwen2.5-3b",
        kind: ModelKind::Llm,
        base_url: "https://huggingface.co/Qwen/Qwen2.5-3B-Instruct-GGUF/resolve/main",
        name: "Qwen 2.5 3B Instruct (Q4_K_M)",
        filename: "qwen2.5-3b-instruct-q4_k_m.gguf",
        remote_filename: None,
        size_bytes: 2_104_932_768,
        sha256: "626b4a6678b86442240e33df819e00132d3ba7dddfe1cdc4fbb18e0a9615c62d",
        memory_mb: 3000,
    },
    ModelSpec {
        id: "qwen2.5-7b",
        kind: ModelKind::Llm,
        base_url: "https://huggingface.co/bartowski/Qwen2.5-7B-Instruct-GGUF/resolve/main",
        name: "Qwen 2.5 7B Instruct (Q4_K_M)",
        filename: "Qwen2.5-7B-Instruct-Q4_K_M.gguf",
        remote_filename: None,
        size_bytes: 4_683_074_240,
        sha256: "65b8fcd92af6b4fefa935c625d1ac27ea29dcb6ee14589c55a8f115ceaaa1423",
        memory_mb: 5600,
    },
    ModelSpec {
        id: "bielik-4.5b",
        kind: ModelKind::Llm,
        base_url: "https://huggingface.co/speakleash/Bielik-4.5B-v3.0-Instruct-GGUF/resolve/main",
        name: "Bielik 4.5B v3.0 Instruct (Q8_0)",
        filename: "Bielik-4.5B-v3.0-Instruct.Q8_0.gguf",
        remote_filename: None,
        size_bytes: 5_061_215_424,
        sha256: "77eafc61197b394566939c7963c66861bb284eec6b183c56f5e531116b724aa6",
        memory_mb: 6200,
    },
    ModelSpec {
        id: "bielik-11b",
        kind: ModelKind::Llm,
        base_url: "https://huggingface.co/speakleash/Bielik-11B-v3.2-Instruct-GGUF/resolve/main",
        name: "Bielik 11B v3.2 Instruct (Q4_K_M)",
        filename: "Bielik-11B-v3.2-Instruct.Q4_K_M.gguf",
        remote_filename: None,
        size_bytes: 6_724_115_232,
        sha256: "e416b191328c0ef938e5e64ba8deb006f8cd95530041fab8d6266279883e0d2c",
        memory_mb: 9400,
    },
];

/// Modele diaryzacji (rozpoznawania mówców), pobierane razem jednym kliknięciem.
pub const AVAILABLE_DIARIZATION_MODELS: &[ModelSpec] = &[
    ModelSpec {
        id: "diar-segmentation",
        kind: ModelKind::Onnx,
        base_url: "https://huggingface.co/csukuangfj/sherpa-onnx-pyannote-segmentation-3-0/resolve/main",
        name: "Pyannote segmentation 3.0 (MIT)",
        filename: "diarization-pyannote-segmentation-3.0.onnx",
        remote_filename: Some("model.onnx"),
        size_bytes: 5_992_913,
        sha256: "220ad67ca923bef2fa91f2390c786097bf305bceb5e261d4af67b38e938e1079",
        memory_mb: 100,
    },
    ModelSpec {
        id: "diar-embedding",
        kind: ModelKind::Onnx,
        base_url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-recongition-models",
        name: "3D-Speaker ERes2Net (Apache-2.0)",
        filename: "3dspeaker_speech_eres2net_base_sv_zh-cn_3dspeaker_16k.onnx",
        remote_filename: None,
        size_bytes: 39_593_762,
        sha256: "f1ee61be04000b50392a63442e5dd9feaea7e81dddd494d3647cf1c3d88a1498",
        memory_mb: 200,
    },
];

/// Konkretna wersja repozytorium, nie `main`: autor podmienia pliki pod tą samą nazwą
/// (enkoder 2026-12-24), a wtedy suma kontrolna przestałaby się zgadzać i nikt nie pobrałby modelu.
const PARAKEET_BASE_URL: &str =
    "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/1b9656b62082e659d631466eedad15e7fa75b2e0";

/// Parakeet TDT 0.6B v3 (NVIDIA, CC BY 4.0), wersja int8 dla sherpa-onnx: jeden model w czterech plikach.
/// Kolejność ma znaczenie: tak podaje je `parakeet::model_paths`.
pub const PARAKEET_MODELS: &[ModelSpec] = &[
    ModelSpec {
        id: "parakeet-encoder",
        kind: ModelKind::Onnx,
        base_url: PARAKEET_BASE_URL,
        name: "Parakeet v3 (CC BY 4.0)",
        filename: "parakeet-tdt-0.6b-v3-encoder.int8.onnx",
        remote_filename: Some("encoder.int8.onnx"),
        size_bytes: 653_312_901,
        sha256: "75746d7d8c3c386eb12e4a853f97bc821c577f2635aba078777ed3466c5dfd2f",
        memory_mb: 1700,
    },
    ModelSpec {
        id: "parakeet-decoder",
        kind: ModelKind::Onnx,
        base_url: PARAKEET_BASE_URL,
        name: "Parakeet v3: decoder",
        filename: "parakeet-tdt-0.6b-v3-decoder.int8.onnx",
        remote_filename: Some("decoder.int8.onnx"),
        size_bytes: 11_845_274,
        sha256: "0222a86147299d4dee90edf95b6d13827edb42ad8b7c9cf0b2582f030937c0b5",
        memory_mb: 60,
    },
    ModelSpec {
        id: "parakeet-joiner",
        kind: ModelKind::Onnx,
        base_url: PARAKEET_BASE_URL,
        name: "Parakeet v3: joiner",
        filename: "parakeet-tdt-0.6b-v3-joiner.int8.onnx",
        remote_filename: Some("joiner.int8.onnx"),
        size_bytes: 6_355_277,
        sha256: "cbd02f3696e9944970111fb439d9c3fd365a80374565f13f2b9c7007d253fc98",
        memory_mb: 40,
    },
    ModelSpec {
        id: "parakeet-tokens",
        kind: ModelKind::Text,
        base_url: PARAKEET_BASE_URL,
        name: "Parakeet v3: tokens",
        filename: "parakeet-tdt-0.6b-v3-tokens.txt",
        remote_filename: Some("tokens.txt"),
        size_bytes: 93_939,
        sha256: "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d",
        memory_mb: 1,
    },
];

/// Szuka tylko wśród modeli Whisper (używane przez transkrypcję).
pub fn find_model_spec(model_id: &str) -> Option<&'static ModelSpec> {
    AVAILABLE_MODELS.iter().find(|m| m.id == model_id)
}

/// Szuka wśród wszystkich modeli (Whisper + LLM) — pobieranie i usuwanie.
pub fn find_any_model_spec(model_id: &str) -> Option<&'static ModelSpec> {
    AVAILABLE_MODELS
        .iter()
        .chain(AVAILABLE_LLM_MODELS.iter())
        .chain(AVAILABLE_DIARIZATION_MODELS.iter())
        .chain(PARAKEET_MODELS.iter())
        .find(|m| m.id == model_id)
}

/// Zainstalowany, poprawny model LLM (ścieżka + specyfikacja): najpierw
/// preferowany, potem pierwszy poprawny z listy.
pub fn resolve_installed_llm(
    app: &AppHandle,
    preferred_id: Option<&str>,
) -> Result<(PathBuf, &'static ModelSpec)> {
    installed_llm_in(&models_dir(app)?, preferred_id)
}

/// Jak `resolve_installed_llm`, dla podanego katalogu modeli.
pub(crate) fn installed_llm_in(dir: &Path, preferred_id: Option<&str>) -> Result<(PathBuf, &'static ModelSpec)> {
    let preferred = preferred_id
        .and_then(|id| AVAILABLE_LLM_MODELS.iter().find(|m| m.id == id));
    preferred
        .into_iter()
        .chain(AVAILABLE_LLM_MODELS.iter())
        .map(|spec| (dir.join(spec.filename), spec))
        .find(|(path, spec)| is_model_file_valid(path, spec))
        .ok_or_else(|| {
            anyhow!(
                "Brak poprawnego modelu LLM (GGUF) w {}. Pobierz model w menedżerze modeli.",
                dir.display()
            )
        })
}

/// Szybka walidacja zainstalowanego modelu: dokładny rozmiar + nagłówek GGML/GGUF.
/// Odrzuca m.in. strony HTML zapisane jako `.bin` przez wadliwe pobieranie w v0.2.0.
pub fn is_model_file_valid(path: &Path, spec: &ModelSpec) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() || meta.len() != spec.size_bytes {
        return false;
    }
    has_expected_magic(path, spec.kind)
}

fn expected_magic(kind: ModelKind) -> [u8; 4] {
    match kind {
        ModelKind::Whisper => GGML_MAGIC_BYTES,
        ModelKind::Llm => GGUF_MAGIC_BYTES,
        // ONNX (protobuf ModelProto) zaczyna się od pola 1 `ir_version`: bajt 0x08. Sprawdzamy tylko ten bajt.
        ModelKind::Onnx => [0x08, 0, 0, 0],
        ModelKind::Text => [0; 4],
    }
}

fn has_expected_magic(path: &Path, kind: ModelKind) -> bool {
    let mut magic = [0u8; 4];
    std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut magic))
        .map(|_| match kind {
            ModelKind::Onnx => magic[0] == expected_magic(kind)[0],
            ModelKind::Text => true,
            _ => magic == expected_magic(kind),
        })
        .unwrap_or(false)
}

#[derive(Clone, Serialize)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub filename: String,
    pub approx_size_mb: u64,
    pub installed: bool,
    pub installed_size_mb: Option<u64>,
    /// Szacowana pamięć potrzebna w trakcie pracy (GB).
    pub memory_gb: f32,
    /// Czy model zmieści się w tym komputerze.
    pub fit: Fit,
}

#[derive(Clone, Serialize)]
pub struct ModelProgressPayload {
    pub model_id: String,
    pub downloaded: u64,
    pub total: u64,
    pub percent: u8,
}

pub fn models_dir(app: &AppHandle) -> Result<PathBuf> {
    let app_data = app
        .path()
        .app_data_dir()
        .map_err(|e| anyhow!("Brak app_data_dir: {e}"))?;
    Ok(app_data.join("models"))
}

#[tauri::command]
pub async fn list_models(app: AppHandle) -> Result<Vec<ModelInfo>, String> {
    list_specs(&app, AVAILABLE_MODELS).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_diarization_models(app: AppHandle) -> Result<Vec<ModelInfo>, String> {
    list_specs(&app, AVAILABLE_DIARIZATION_MODELS).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_parakeet_models(app: AppHandle) -> Result<Vec<ModelInfo>, String> {
    list_specs(&app, PARAKEET_MODELS).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_llm_models(app: AppHandle) -> Result<Vec<ModelInfo>, String> {
    list_specs(&app, AVAILABLE_LLM_MODELS).map_err(|e| e.to_string())
}

fn list_specs(app: &AppHandle, specs: &[ModelSpec]) -> Result<Vec<ModelInfo>> {
    let dir = models_dir(app)?;
    let sys = system_info();
    let list = specs
        .iter()
        .map(|spec| {
            let path = dir.join(spec.filename);
            let installed_size_mb = std::fs::metadata(&path)
                .ok()
                .map(|m| m.len() / (1024 * 1024));
            ModelInfo {
                id: spec.id.to_string(),
                name: spec.name.to_string(),
                filename: spec.filename.to_string(),
                approx_size_mb: spec.approx_size_mb(),
                installed: is_model_file_valid(&path, spec),
                installed_size_mb,
                memory_gb: spec.memory_gb(),
                fit: assess_fit(spec.memory_gb(), &sys),
            }
        })
        .collect();
    Ok(list)
}

#[tauri::command]
pub async fn check_model(app: AppHandle) -> Result<bool, String> {
    let models = list_models(app).await?;
    Ok(models.iter().any(|m| m.installed))
}

#[tauri::command]
pub async fn download_model(app: AppHandle, model_id: Option<String>) -> Result<String, String> {
    let id = model_id.unwrap_or_else(|| "small".to_string());
    download_model_inner(app, &id)
        .await
        .map_err(|e| e.to_string())
}

async fn download_model_inner(app: AppHandle, model_id: &str) -> Result<String> {
    let spec = find_any_model_spec(model_id)
        .ok_or_else(|| anyhow!("Nieznany identyfikator modelu: {model_id}"))?;

    let dir = models_dir(&app)?;
    std::fs::create_dir_all(&dir)
        .map_err(|e| anyhow!("Nie można utworzyć katalogu models: {e}"))?;

    let model_path = dir.join(spec.filename);
    let tmp_path = dir.join(format!("{}.part", spec.filename));

    if let Err(e) = download_to_part(&app, spec, &tmp_path).await {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(e);
    }

    // Zastępuje także uszkodzony plik pozostawiony przez v0.2.0.
    std::fs::rename(&tmp_path, &model_path)
        .map_err(|e| anyhow!("Nie można przenieść modelu: {e}"))?;

    let _ = app.emit(
        "model-download-progress",
        ModelProgressPayload {
            model_id: spec.id.to_string(),
            downloaded: spec.size_bytes,
            total: spec.size_bytes,
            percent: 100,
        },
    );

    Ok(model_path.display().to_string())
}

async fn download_to_part(app: &AppHandle, spec: &ModelSpec, tmp_path: &Path) -> Result<()> {
    let client = reqwest::Client::builder()
        .user_agent(concat!("ai-transkrypt/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(30))
        .read_timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| anyhow!("Nie można utworzyć klienta HTTP: {e}"))?;

    let resp = client
        .get(spec.url())
        .send()
        .await
        .map_err(|e| anyhow!("Błąd pobierania: {e}"))?;

    if !resp.status().is_success() {
        return Err(anyhow!("Serwer zwrócił błąd: {}", resp.status()));
    }

    if let Some(len) = resp.content_length() {
        if len != spec.size_bytes {
            return Err(anyhow!(
                "Nieoczekiwany rozmiar modelu {} z serwera: {} B (oczekiwano {} B)",
                spec.filename,
                len,
                spec.size_bytes
            ));
        }
    }

    let total = spec.size_bytes;
    let mut downloaded: u64 = 0;
    let mut hasher = Sha256::new();
    let mut last_percent: Option<u8> = None;
    let mut stream = resp.bytes_stream();
    let mut file = std::fs::File::create(tmp_path)
        .map_err(|e| anyhow!("Nie można utworzyć pliku tymczasowego: {e}"))?;

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| anyhow!("Błąd strumienia: {e}"))?;
        downloaded += chunk.len() as u64;
        if downloaded > total {
            return Err(anyhow!(
                "Pobrany plik {} jest większy niż oczekiwano ({} B)",
                spec.filename,
                total
            ));
        }
        hasher.update(&chunk);
        file.write_all(&chunk)
            .map_err(|e| anyhow!("Błąd zapisu: {e}"))?;

        let percent = ((downloaded as f64 / total as f64) * 100.0).min(100.0) as u8;
        if last_percent != Some(percent) {
            last_percent = Some(percent);
            let _ = app.emit(
                "model-download-progress",
                ModelProgressPayload {
                    model_id: spec.id.to_string(),
                    downloaded,
                    total,
                    percent,
                },
            );
        }
    }

    file.flush().map_err(|e| anyhow!("Błąd flush: {e}"))?;
    file.sync_all().map_err(|e| anyhow!("Błąd sync: {e}"))?;
    drop(file);

    if downloaded != total {
        return Err(anyhow!(
            "Pobieranie {} przerwane: {} z {} B",
            spec.filename,
            downloaded,
            total
        ));
    }

    let digest = format!("{:x}", hasher.finalize());
    if digest != spec.sha256 {
        return Err(anyhow!(
            "Suma kontrolna SHA-256 modelu {} się nie zgadza (plik uszkodzony lub podmieniony)",
            spec.filename
        ));
    }

    if !has_expected_magic(tmp_path, spec.kind) {
        let format = match spec.kind {
            ModelKind::Whisper => "GGML",
            ModelKind::Llm => "GGUF",
            ModelKind::Onnx => "ONNX",
            ModelKind::Text => "TXT",
        };
        return Err(anyhow!(
            "Pobrany plik {} nie jest modelem {format}",
            spec.filename
        ));
    }

    Ok(())
}

#[tauri::command]
pub async fn delete_model(app: AppHandle, model_id: String) -> Result<(), String> {
    delete_model_inner(app, &model_id)
        .await
        .map_err(|e| e.to_string())
}

async fn delete_model_inner(app: AppHandle, model_id: &str) -> Result<()> {
    let spec = find_any_model_spec(model_id)
        .ok_or_else(|| anyhow!("Nieznany identyfikator modelu: {model_id}"))?;
    let dir = models_dir(&app)?;
    let target = dir.join(spec.filename);
    if target.exists() {
        std::fs::remove_file(&target)
            .map_err(|e| anyhow!("Nie można usunąć pliku modelu: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_specs() -> Vec<&'static ModelSpec> {
        AVAILABLE_MODELS.iter().chain(AVAILABLE_LLM_MODELS).chain(AVAILABLE_DIARIZATION_MODELS).chain(PARAKEET_MODELS).collect()
    }

    #[test]
    fn model_ids_and_filenames_are_unique() {
        let all = all_specs();
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert_ne!(a.id, b.id);
                assert_ne!(a.filename, b.filename);
            }
        }
    }

    #[test]
    fn parakeet_files_come_from_a_pinned_revision() {
        assert_eq!(PARAKEET_MODELS.len(), 4);
        for spec in PARAKEET_MODELS {
            assert!(!spec.url().contains("/resolve/main/"), "{}", spec.url());
            assert!(spec.id.starts_with("parakeet-"));
            assert!(find_any_model_spec(spec.id).is_some());
            assert!(find_model_spec(spec.id).is_none(), "Parakeet nie może trafić do Whispera");
        }
    }

    #[test]
    fn readme_models_are_available() {
        for id in ["tiny", "base", "small", "medium", "large-v3-turbo"] {
            assert!(find_model_spec(id).is_some(), "brak modelu {id}");
        }
    }

    #[test]
    fn urls_point_to_model_files() {
        for spec in AVAILABLE_MODELS {
            let url = spec.url();
            assert!(url.starts_with("https://huggingface.co/ggerganov/whisper.cpp/resolve/main/"));
            assert!(url.ends_with(spec.filename));
        }
    }

    #[test]
    fn llm_models_are_gguf_from_huggingface() {
        for spec in AVAILABLE_LLM_MODELS {
            assert_eq!(spec.kind, ModelKind::Llm);
            assert!(spec.url().starts_with("https://huggingface.co/"));
            assert!(spec.filename.ends_with(".gguf"));
            assert!(find_any_model_spec(spec.id).is_some());
            assert!(find_model_spec(spec.id).is_none(), "LLM nie może trafić do Whispera");
        }
    }

    #[test]
    fn memory_estimates_cover_model_files() {
        for spec in all_specs() {
            assert!(
                spec.memory_mb as u64 * 1024 * 1024 > spec.size_bytes,
                "{}: pamięć w trakcie pracy musi być większa niż plik",
                spec.id
            );
        }
    }

    #[test]
    fn sha256_values_are_well_formed() {
        for spec in all_specs() {
            assert_eq!(spec.sha256.len(), 64, "{}", spec.id);
            assert!(spec.sha256.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
        }
    }

    #[test]
    fn validation_rejects_html_and_wrong_size() {
        let dir = std::env::temp_dir().join(format!("ai-transkrypt-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let spec = find_model_spec("tiny").unwrap();

        let html = dir.join("html.bin");
        std::fs::write(&html, b"<!doctype html><html>Hugging Face</html>").unwrap();
        assert!(!is_model_file_valid(&html, spec));

        let short = dir.join("short.bin");
        std::fs::write(&short, b"lmgg\0\0\0\0").unwrap();
        assert!(has_expected_magic(&short, ModelKind::Whisper));
        assert!(!has_expected_magic(&short, ModelKind::Llm));
        assert!(!is_model_file_valid(&short, spec));

        assert!(!is_model_file_valid(&dir.join("missing.bin"), spec));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
