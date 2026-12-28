# Builds a separate "SiloWhisper Beta" installer (NSIS) from the current commit.
# The beta has its own name, identifier and data, so it does not touch the normal SiloWhisper.
# Usage: powershell -ExecutionPolicy Bypass -File scripts\build-windows-beta.ps1
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = "C:\t" }  # MSVC fails on long paths
$env:GGML_NATIVE = "OFF"
# The cmake crate replaces the MSVC Release flags with its own, without /O2. Without these two lines
# whisper.cpp is not optimized and runs about 10 times slower on the processor.
$env:CMAKE_C_FLAGS_RELEASE = "-MD -O2 -Ob2 -DNDEBUG"
$env:CMAKE_CXX_FLAGS_RELEASE = $env:CMAKE_C_FLAGS_RELEASE
# CMake caches of whisper.cpp. Newer cargo versions use whisper-rs-sys\<hash> instead of whisper-rs-sys-<hash>.
function Get-WhisperCaches {
  $build = Join-Path $env:CARGO_TARGET_DIR "release\build"
  Get-ChildItem "$build\whisper-rs-sys-*\out\build\CMakeCache.txt" -ErrorAction SilentlyContinue
  Get-ChildItem "$build\whisper-rs-sys\*\out\build\CMakeCache.txt" -ErrorAction SilentlyContinue
}
function Test-Optimized($cache) {
  foreach ($name in "CMAKE_C_FLAGS_RELEASE", "CMAKE_CXX_FLAGS_RELEASE") {
    if (-not (Select-String -Path $cache.FullName -Pattern "^${name}:.*O2" -Quiet)) { return $false }
  }
  return $true
}
# Cargo does not rebuild whisper.cpp when these variables change, so drop a build made with other flags.
if (@(Get-WhisperCaches | Where-Object { -not (Test-Optimized $_) }).Count -gt 0) {
  "whisper.cpp was built without optimization, building it again"
  cargo clean --release -p whisper-rs-sys --manifest-path src-tauri\Cargo.toml
  if ($LASTEXITCODE -ne 0) { exit 1 }
  # What is left comes from another cargo version and is not used; it would only fail the check below.
  Get-WhisperCaches | Where-Object { -not (Test-Optimized $_) } | Remove-Item
}
$count = git rev-list --count HEAD
# Same as on Linux and macOS: higher than the last release, so the beta offers no "update" to an older version.
$version = "$((Get-Content package.json -Raw | ConvertFrom-Json).version)-alpha.$count"
$config = @"
{
  "productName": "SiloWhisper Beta",
  "mainBinaryName": "silowhisper-beta",
  "version": "$version",
  "identifier": "pl.hasz2k.ai-transkrypt.beta",
  "app": {"windows": [{"title": "SiloWhisper Beta", "width": 1200, "height": 800,
    "minWidth": 1000, "minHeight": 700, "resizable": true}]},
  "bundle": {"createUpdaterArtifacts": false}
}
"@
$file = Join-Path $env:TEMP "silowhisper-beta.json"
# No BOM: Tauri cannot parse JSON that starts with one.
[IO.File]::WriteAllText($file, $config)
npm.cmd run tauri -- build --bundles nsis --config $file
if ($LASTEXITCODE -ne 0) { exit 1 }
$caches = @(Get-WhisperCaches)
if ($caches.Count -eq 0 -or @($caches | Where-Object { -not (Test-Optimized $_) }).Count -gt 0) {
  "ERROR: whisper.cpp is not optimized (no O2 in CMakeCache.txt). Do not use this installer."
  exit 1
}
Get-ChildItem "$env:CARGO_TARGET_DIR\release\bundle\nsis\*Beta*$version*setup.exe" | ForEach-Object { "OK: $($_.FullName)" }
