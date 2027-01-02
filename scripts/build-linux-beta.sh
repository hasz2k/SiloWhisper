#!/usr/bin/env bash
# Buduje na tym komputerze osobną aplikację „SiloWhisper Beta” (AppImage) z bieżącego commita.
# Beta ma własną nazwę, identyfikator i dane, więc nie rusza zwykłego SiloWhispera.
# To paczka do testów na tym systemie, nie do wydania (wymaga tutejszego glibc).
# Użycie: bash scripts/build-linux-beta.sh [KATALOG]   (domyślnie ~/Aplikacje)
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
OUT="${1:-$HOME/Aplikacje}"
mkdir -p "$OUT"
# Wersja z package.json + numer commita (np. 0.5.2-alpha.180): wyższa niż ostatnie wydanie,
# więc beta nie proponuje „aktualizacji” do starszej wersji.
version="$(node -p "require('./package.json').version")-alpha.$(git rev-list --count HEAD)"
target="$PWD/src-tauri/target/release"
rm -rf "$target"/bundle/appimage/*Beta*
# linuxdeploy (AppImage) szuka bibliotek llama-server w systemie, a one są w resources/llama-libs.
export LD_LIBRARY_PATH="$PWD/src-tauri/resources/llama-libs${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
# Nowy shaderc odrzuca część shaderów whisper.cpp (opis w środku).
export PATH="$PWD/scripts/glslc-fix:$PATH"
export GGML_NATIVE=OFF APPIMAGE_EXTRACT_AND_RUN=1 NO_STRIP=1
npm run tauri build -- --bundles appimage --config '{
  "productName": "SiloWhisper Beta",
  "mainBinaryName": "silowhisper-beta",
  "version": "'"$version"'",
  "identifier": "pl.hasz2k.ai-transkrypt.beta",
  "app": {"windows": [{"title": "SiloWhisper Beta", "width": 1200, "height": 800,
    "minWidth": 1000, "minHeight": 700, "resizable": true}]},
  "bundle": {"createUpdaterArtifacts": false}
}'
app="$OUT/SiloWhisper-Beta-$version.AppImage"
install -m755 "$target"/bundle/appimage/*Beta*.AppImage "$app"
echo "OK: $app ($(git rev-parse --short HEAD))"
