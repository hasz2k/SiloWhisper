# macOS: budowanie ze źródeł

Potrzebne: Mac z układem Apple, Xcode Command Line Tools (`xcode-select --install`), Node.js 22+, Rust i CMake.

## Kod i zależności
```
git clone https://github.com/hasz2k/SiloWhisper.git
cd SiloWhisper
npm ci
bash scripts/fetch-llama.sh
bash scripts/build-diarize.sh
bash scripts/build-apple-speech.sh
```

## Sprawdzenie i uruchomienie
```
npm run build
cd src-tauri && cargo test && cd ..
npm run tauri dev
```

## Paczka dmg
```
MACOSX_DEPLOYMENT_TARGET=13.0 CMAKE_OSX_DEPLOYMENT_TARGET=13.0 npm run tauri build
```
dmg będzie w `src-tauri/target/release/bundle/dmg/`. Aplikacja zbudowana lokalnie nie jest notaryzowana.
Jeśli macOS ją zablokuje, uruchom `xattr -cr` na zainstalowanej aplikacji w `/Applications`.
