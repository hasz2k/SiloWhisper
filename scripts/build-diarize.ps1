# Buduje sidecar rozpoznawania mówców (sidecars/diarize) i kopiuje go tam, gdzie oczekuje go Tauri:
#   src-tauri/binaries/ai-transkrypt-diarize-<target-triple>.exe
# Odpowiednik scripts/build-diarize.sh dla Windows (PowerShell).
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$triple = (rustc -vV | Select-String "^host: ").ToString().Substring(6).Trim()
Push-Location (Join-Path $root "sidecars/diarize")
try {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build nie powiodło się" }
} finally {
    Pop-Location
}
$bin = Join-Path $root "src-tauri/binaries"
New-Item -ItemType Directory -Force -Path $bin | Out-Null
$dest = Join-Path $bin "ai-transkrypt-diarize-$triple.exe"
# CARGO_TARGET_DIR (np. krótka ścieżka C:\t) zmienia miejsce, w którym cargo zapisuje wynik.
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root "sidecars/diarize/target" }
Copy-Item (Join-Path $target "release/ai-transkrypt-diarize.exe") $dest -Force
Write-Host "==> $dest"
