#!/usr/bin/env bash
# Buduje sidecar rozpoznawania mówców (sidecars/diarize) i kopiuje go tam, gdzie oczekuje go Tauri:
#   src-tauri/binaries/ai-transkrypt-diarize-<target-triple>
# Osobny program, bo gotowe biblioteki sherpa-onnx nie mogą być w jednym pliku z whisper.cpp.
# Wymaga: cargo (pobiera gotowe statyczne biblioteki sherpa-onnx z GitHuba przy pierwszym budowaniu).
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
triple="$(rustc -vV | sed -n 's/^host: //p')"
(cd "$ROOT/sidecars/diarize" && cargo build --release)
mkdir -p "$ROOT/src-tauri/binaries"
ext=""
case "$triple" in *windows*) ext=".exe" ;; esac
# CARGO_TARGET_DIR (np. krótka ścieżka C:\t na Windows) zmienia miejsce, w którym cargo zapisuje wynik.
target_dir="${CARGO_TARGET_DIR:-$ROOT/sidecars/diarize/target}"
cp "$target_dir/release/ai-transkrypt-diarize$ext" \
   "$ROOT/src-tauri/binaries/ai-transkrypt-diarize-$triple$ext"
echo "==> src-tauri/binaries/ai-transkrypt-diarize-$triple$ext"
