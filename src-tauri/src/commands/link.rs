//! Transkrypcja z linku: pobiera plik audio lub wideo spod bezpośredniego adresu do folderu nagrań.
//! Strony z odtwarzaczem (YouTube itp.) nie są obsługiwane.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use futures_util::StreamExt;
use reqwest::header::CONTENT_TYPE;
use reqwest::Url;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::commands::capture_mix::{free_path, sanitize_stem};
use crate::commands::queue::MEDIA_EXTENSIONS;
use crate::commands::recordings;

/// Kody błędów, które okno programu tłumaczy na swój język (`linkErrors` w LinkInput.tsx).
const BAD_URL: &str = "link-bad-url";
const NOT_MEDIA: &str = "link-not-media";
const TOO_LARGE: &str = "link-too-large";
const CANCELLED: &str = "link-cancelled";

/// Radio internetowe nadaje bez końca, więc pobieranie musi mieć granicę.
const MAX_BYTES: u64 = 4 * 1024 * 1024 * 1024;

#[derive(Default)]
pub struct LinkState {
    cancel: AtomicBool,
}

#[derive(Clone, Serialize)]
struct Progress {
    bytes: u64,
    /// `None`, gdy serwer nie podał rozmiaru.
    percent: Option<u8>,
}

fn url_extension(url: &Url) -> Option<&'static str> {
    let ext = Path::new(url.path()).extension()?.to_str()?.to_lowercase();
    MEDIA_EXTENSIONS.iter().copied().find(|e| *e == ext)
}

fn type_extension(content_type: &str) -> Option<&'static str> {
    Some(match content_type.split(';').next()?.trim().to_lowercase().as_str() {
        "audio/mpeg" | "audio/mp3" => "mp3",
        "audio/wav" | "audio/x-wav" | "audio/wave" | "audio/vnd.wave" => "wav",
        "audio/flac" | "audio/x-flac" => "flac",
        "audio/ogg" | "application/ogg" => "ogg",
        "audio/opus" => "opus",
        "audio/aac" | "audio/x-aac" | "audio/aacp" => "aac",
        "audio/aiff" | "audio/x-aiff" => "aiff",
        "audio/x-caf" => "caf",
        "audio/webm" | "video/webm" => "webm",
        "audio/mp4" | "audio/x-m4a" | "audio/m4a" => "m4a",
        "video/mp4" => "mp4",
        "video/x-m4v" => "m4v",
        "video/quicktime" => "mov",
        "audio/3gpp" | "video/3gpp" => "3gp",
        "video/x-matroska" => "mkv",
        "audio/x-matroska" => "mka",
        _ => return None,
    })
}

async fn download(link: &str, dir: &Path, max: u64, cancel: &AtomicBool, progress: impl Fn(Progress)) -> Result<PathBuf, String> {
    let url = Url::parse(link.trim()).ok().filter(|u| matches!(u.scheme(), "http" | "https")).ok_or(BAD_URL)?;
    let client = reqwest::Client::builder()
        .user_agent(concat!("SiloWhisper/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(30))
        .read_timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client.get(url.clone()).send().await.map_err(|e| e.without_url().to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let content_type = resp.headers().get(CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    if content_type.starts_with("text/") {
        return Err(NOT_MEDIA.into());
    }
    let ext = url_extension(&url)
        .or_else(|| url_extension(resp.url()))
        .or_else(|| type_extension(&content_type))
        .ok_or(NOT_MEDIA)?;
    let total = resp.content_length().filter(|t| *t > 0);
    if total.is_some_and(|t| t > max) {
        return Err(TOO_LARGE.into());
    }

    let stem = Path::new(url.path()).file_stem().and_then(|s| s.to_str()).unwrap_or("link");
    let target = free_path(dir, &sanitize_stem(stem), ext);
    // Usuwa się sam przy błędzie i anulowaniu.
    let mut part = tempfile::Builder::new().suffix(".part").tempfile_in(dir).map_err(|e| e.to_string())?;
    let mut bytes = 0u64;
    let mut shown = u64::MAX;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        if cancel.load(Ordering::SeqCst) {
            return Err(CANCELLED.into());
        }
        let chunk = chunk.map_err(|e| e.without_url().to_string())?;
        bytes += chunk.len() as u64;
        if bytes > max {
            return Err(TOO_LARGE.into());
        }
        part.write_all(&chunk).map_err(|e| e.to_string())?;
        // Najwyżej jedno zdarzenie na 1 MB.
        if bytes >> 20 != shown {
            shown = bytes >> 20;
            progress(Progress { bytes, percent: total.map(|t| (bytes * 100 / t).min(100) as u8) });
        }
    }
    if bytes == 0 {
        return Err(NOT_MEDIA.into());
    }
    part.persist(&target).map_err(|e| e.to_string())?;
    Ok(target)
}

#[tauri::command]
pub async fn download_link(app: AppHandle, url: String, state: State<'_, LinkState>) -> Result<String, String> {
    state.cancel.store(false, Ordering::SeqCst);
    let emit = |p: Progress| drop(app.emit("link-download-progress", p));
    let path = download(&url, &recordings::dir(), MAX_BYTES, &state.cancel, emit).await?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn cancel_link_download(state: State<LinkState>) {
    state.cancel.store(true, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// Serwer na jedno zapytanie; zwraca adres z podaną ścieżką.
    async fn serve(path: &str, content_type: &str, body: &'static [u8]) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}{path}", listener.local_addr().unwrap());
        let head = format!("HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let _ = socket.read(&mut [0u8; 4096]).await;
            let _ = socket.write_all(head.as_bytes()).await;
            let _ = socket.write_all(body).await;
        });
        url
    }

    #[tokio::test]
    async fn saves_media_and_rejects_the_rest() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let get = |url: String, max: u64, cancel: &'static AtomicBool| async move { download(&url, dir, max, cancel, |_| {}).await };
        static RUN: AtomicBool = AtomicBool::new(false);
        static STOP: AtomicBool = AtomicBool::new(true);

        // Rozszerzenie z adresu, a drugi plik o tej samej nazwie nie nadpisuje pierwszego.
        for name in ["odc_1.mp3", "odc_1-2.mp3"] {
            let url = serve("/a/odc%1.MP3?x=1", "application/octet-stream", b"abc").await;
            let saved = get(url, 10, &RUN).await.unwrap();
            assert_eq!(saved, dir.join(name));
            assert_eq!(std::fs::read(saved).unwrap(), b"abc");
        }
        // Adres bez rozszerzenia: decyduje typ podany przez serwer.
        let url = serve("/stream", "audio/mpeg; charset=x", b"abc").await;
        assert_eq!(get(url, 10, &RUN).await.unwrap(), dir.join("stream.mp3"));

        // Strona zamiast pliku, także gdy adres udaje plik.
        let url = serve("/film.mp4", "text/html", b"<html>").await;
        assert_eq!(get(url, 10, &RUN).await.unwrap_err(), NOT_MEDIA);
        let url = serve("/a.mp3", "audio/mpeg", b"abcdef").await;
        assert_eq!(get(url, 5, &RUN).await.unwrap_err(), TOO_LARGE);
        let url = serve("/a.mp3", "audio/mpeg", b"abc").await;
        assert_eq!(get(url, 10, &STOP).await.unwrap_err(), CANCELLED);
        for bad in ["", "plik.mp3", "file:///etc/passwd", "ftp://a/b.mp3"] {
            assert_eq!(get(bad.into(), 10, &RUN).await.unwrap_err(), BAD_URL, "{bad}");
        }
        assert_eq!(std::fs::read_dir(dir).unwrap().count(), 3, "zostały resztki po nieudanych pobraniach");
    }
}
