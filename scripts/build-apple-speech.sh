#!/usr/bin/env bash
# Buduje pomocnika silnika Apple (tylko macOS) do src-tauri/binaries/ai-transkrypt-apple-speech-<triple>.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ "$(uname)" == "Darwin" ]] || { echo "Tylko na macOS."; exit 1; }
triple="$(rustc -vV | sed -n 's/^host: //p')"
arch="${triple%%-*}"; [[ "$arch" == "aarch64" ]] && arch=arm64
swift build -c release --package-path sidecars/apple-speech --arch "$arch"
mkdir -p src-tauri/binaries
cp "sidecars/apple-speech/.build/$( [[ $arch == arm64 ]] && echo arm64 || echo x86_64 )-apple-macosx/release/apple-speech" \
   "src-tauri/binaries/ai-transkrypt-apple-speech-$triple"
echo "Zbudowano src-tauri/binaries/ai-transkrypt-apple-speech-$triple"
