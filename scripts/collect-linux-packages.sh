#!/usr/bin/env bash
# Zbiera paczki Linux po `tauri build`, dokłada tar.gz i sprawdza, czy ruszą na starszych systemach.
# Użycie: bash scripts/collect-linux-packages.sh KATALOG
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
[ $# -eq 1 ] || { echo "Użycie: $0 KATALOG" >&2; exit 2; }
mkdir -p "$1"
OUT="$(cd "$1" && pwd)"
MAX_GLIBC="${MAX_GLIBC:-2.39}"   # Ubuntu 24.04; tyle obiecuje README
version="$(node -p "require('$ROOT/package.json').version")"
rel="${CARGO_TARGET_DIR:-$ROOT/src-tauri/target}/release"
bins=(silowhisper ai-transkrypt-llama-server ai-transkrypt-diarize)

# whisper.cpp pod procesor tej maszyny wywala się na innych. Sprawdzamy najnowszą konfigurację.
# Cargo trzyma ją w build/whisper-rs-sys-<hash>/ albo (nowsze) build/whisper-rs-sys/<hash>/.
cache="$(find "$rel/build" -path '*whisper-rs-sys*/out/build/CMakeCache.txt' -printf '%T@ %p\n' | sort -rn | head -n 1 | cut -d' ' -f2-)"
[ -n "$cache" ] || { echo "BŁĄD: brak konfiguracji whisper.cpp w $rel/build" >&2; exit 1; }
grep -q '^GGML_NATIVE:.*=OFF' "$cache" || { echo "BŁĄD: whisper.cpp bez GGML_NATIVE=OFF" >&2; exit 1; }

for b in "${bins[@]}"; do
  need="$(objdump -T "$rel/$b" | grep -v ' w ' | grep -oE 'GLIBC_[0-9.]+' | cut -d_ -f2 | sort -Vu | tail -n 1)"
  [ -n "$need" ] || { echo "BŁĄD: nie odczytano wersji glibc z $b" >&2; exit 1; }
  echo "$b: glibc $need"
  if [ "$(printf '%s\n' "$need" "$MAX_GLIBC" | sort -V | tail -n 1)" != "$MAX_GLIBC" ]; then
    echo "BŁĄD: $b wymaga glibc $need, dozwolone do $MAX_GLIBC" >&2
    exit 1
  fi
done

stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
for b in "${bins[@]}"; do install -m755 "$rel/$b" "$stage/$b"; done
mkdir -p "$stage/resources"
for d in fonts licenses llama-libs vad; do cp -r "$ROOT/src-tauri/resources/$d" "$stage/resources/"; done
cp "$ROOT/LICENSE" "$stage/"
# Czy programy ruszają z samymi bibliotekami z paczki i z systemu.
if ldd "$stage/silowhisper" | grep 'not found'; then echo "BŁĄD: brak bibliotek dla silowhisper" >&2; exit 1; fi
LD_LIBRARY_PATH="$stage/resources/llama-libs" "$stage/ai-transkrypt-llama-server" --version

tar -C "$stage" --owner=0 --group=0 -czf "$OUT/silowhisper-$version-linux-x86_64.tar.gz" "${bins[@]}" resources LICENSE

cp "$rel"/bundle/deb/*"_${version}_amd64.deb" "$rel"/bundle/rpm/*"-${version}-1.x86_64.rpm" \
   "$rel"/bundle/appimage/*"_${version}_amd64.AppImage" "$OUT/"
(cd "$OUT" && sha256sum *.deb *.rpm *.AppImage *.tar.gz | tee SHA256SUMS-linux)
