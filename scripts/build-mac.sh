#!/usr/bin/env bash
# Buduje na Macu (ssh: mac-builder) osobną aplikację „SiloWhisper Beta” z bieżącego commita,
# instaluje ją w /Applications i otwiera do testów. Zwykły SiloWhisper zostaje nietknięty:
# Beta ma własną nazwę, identyfikator, dane i zgody systemowe.
# Uruchamiać na Linuksie. Na Maca trafiają tylko commity, prosto przez ssh, z pominięciem GitHuba.
#
# Użycie:  ./scripts/build-mac.sh [--no-open] [--dmg KATALOG]   (--dmg: kopiuje też obraz dmg na tego Linuksa)
# Pełny log na Macu: ~/Library/Logs/silowhisper-build.log
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

OPEN=1
DMG_DIR=""
while [ $# -gt 0 ]; do
  case "$1" in
    --no-open) OPEN=0 ;;
    --dmg) DMG_DIR="${2:?--dmg wymaga katalogu}"; shift ;;
    *) echo "Użycie: $0 [--no-open] [--dmg KATALOG]" >&2; exit 2 ;;
  esac
  shift
done
[ -z "$DMG_DIR" ] || mkdir -p "$DMG_DIR"

if [ -n "$(git status --porcelain -uno)" ]; then
  echo "UWAGA: niezacommitowane zmiany NIE trafią na Maca." >&2
fi

# Osobny ref: nie rusza żadnej gałęzi na Macu.
git push --quiet --force mac-builder:AI-transkrypt HEAD:refs/linux/build

ssh -o BatchMode=yes mac-builder "OPEN=$OPEN DMG=$([ -n "$DMG_DIR" ] && echo 1 || echo 0) zsh -l -c 'bash -s'" <<'REMOTE'
set -euo pipefail

# Wynik polecenia idzie do logu; na ekran tylko nazwa kroku albo same błędy.
step() {
  local name="$1"; shift
  echo "==> $name"
  if ! "$@" >>"$LOG" 2>&1; then
    echo "BŁĄD: $name" >&2
    grep -E '^error|error\[|error:|panicked|npm (ERR|error)' "$LOG" | head -n 40 >&2 || true
    echo "--- koniec logu ($LOG):" >&2
    tail -n 25 "$LOG" >&2
    exit 1
  fi
}

main() {
  cd ~/AI-transkrypt
  LOG="$HOME/Library/Logs/silowhisper-build.log"
  : >"$LOG"

  if [ -n "$(git status --porcelain -uno)" ]; then
    echo "Na Macu są lokalne zmiany, nie ruszam ich:" >&2
    git status --short -uno >&2
    exit 1
  fi
  git checkout --quiet --detach refs/linux/build

  if [ ! -f node_modules/.package-lock.json ] || [ package-lock.json -nt node_modules/.package-lock.json ]; then
    step "npm ci" npm ci
  fi

  local llama=src-tauri/binaries/ai-transkrypt-llama-server-aarch64-apple-darwin
  if [ ! -f "$llama" ] || [ scripts/fetch-llama.sh -nt "$llama" ]; then
    step "llama-server" bash scripts/fetch-llama.sh
  fi
  step "moduł mówców" bash scripts/build-diarize.sh
  step "silnik macOS" bash scripts/build-apple-speech.sh

  # Jak w build-linux-beta.sh: wersja z package.json + numer commita, wyższa niż ostatnie wydanie,
  # więc beta nie proponuje „aktualizacji” do starszej wersji.
  local version
  version="$(node -p "require('./package.json').version")-alpha.$(git rev-list --count HEAD)"
  local built="src-tauri/target/release/bundle/macos/SiloWhisper Beta.app"
  local app="/Applications/SiloWhisper Beta.app"
  # Bez paczek aktualizacji, więc klucz podpisu nie jest potrzebny na Macu.
  # Podpis ad-hoc całej paczki ustawia tauri.conf.json (signingIdentity "-"), tak jak w wydaniu.
  step "SiloWhisper Beta $version" caffeinate -i npm run tauri build -- --bundles app --config '{
    "productName": "SiloWhisper Beta",
    "mainBinaryName": "silowhisper-beta",
    "version": "'"$version"'",
    "identifier": "pl.hasz2k.ai-transkrypt.beta",
    "app": {"windows": [{"title": "SiloWhisper Beta", "width": 1200, "height": 800,
      "minWidth": 1000, "minHeight": 700, "resizable": true}]},
    "bundle": {"createUpdaterArtifacts": false}
  }'
  step "podpis" codesign --verify --deep --strict "$built"

  # Obraz dmg dla innych Maców (exFAT na pendrivie nie przenosi dowiązań z paczki .app).
  local dmg="$HOME/Library/Caches/silowhisper-beta.dmg"
  rm -f "$dmg"
  if [ "$DMG" = 1 ]; then
    local stage
    stage="$(mktemp -d)"
    step "dmg: kopia" ditto "$built" "$stage/SiloWhisper Beta.app"
    ln -s /Applications "$stage/Applications"
    step "dmg" hdiutil create -volname "SiloWhisper Beta" -srcfolder "$stage" -fs HFS+ -format UDZO -ov "$dmg"
    rm -rf "$stage"
  fi

  # Stara Beta musi się zamknąć, zanim ją podmienimy.
  pkill -x silowhisper-beta || true
  for _ in 1 2 3 4 5 6 7 8 9 10; do
    pgrep -x silowhisper-beta >/dev/null || break
    sleep 1
  done
  if pgrep -x silowhisper-beta >/dev/null; then
    echo "Zbudowane, ale stara Beta nadal działa: zamknij ją i uruchom skrypt ponownie." >&2
    exit 1
  fi
  # Przenosimy zamiast kopiować: druga kopia o tym samym identyfikatorze myli macOS.
  step "instalacja" rm -rf "$app"
  step "instalacja: $app" mv "$built" "$app"
  if [ "$OPEN" = 1 ]; then
    open "$app"
  fi
  echo "OK: $(git rev-parse --short HEAD), ${SECONDS} s"
}

# /dev/null: npm i cargo nie mogą zjeść reszty skryptu ze stdin.
main </dev/null
REMOTE

if [ -n "$DMG_DIR" ]; then
  out="$DMG_DIR/SiloWhisper-Beta-$(node -p "require('./package.json').version")-alpha.$(git rev-list --count HEAD)-mac.dmg"
  scp -q -o BatchMode=yes mac-builder:Library/Caches/silowhisper-beta.dmg "$out"
  echo "OK: $out"
fi
