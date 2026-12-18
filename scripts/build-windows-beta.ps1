# Builds a separate "SiloWhisper Beta" installer (NSIS) from the current commit.
# The beta has its own name, identifier and data, so it does not touch the normal SiloWhisper.
# Usage: powershell -ExecutionPolicy Bypass -File scripts\build-windows-beta.ps1
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = "C:\t" }  # MSVC fails on long paths
$env:GGML_NATIVE = "OFF"
$count = git rev-list --count HEAD
$version = "0.5.1-$count"  # higher than the released 0.5.0, so the beta offers no "update" to it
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
Get-ChildItem "$env:CARGO_TARGET_DIR\release\bundle\nsis\*Beta*$version*setup.exe" | ForEach-Object { "OK: $($_.FullName)" }
