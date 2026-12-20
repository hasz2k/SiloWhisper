# Windows: co jest potrzebne

Stan (2026-12-05): aplikacja działa na Windows 10 Pro 22H2 z kartą RX 5500 XT. Instalator `ai-transkrypt_0.4.0_x64-setup.exe` jest zbudowany.

## Programy
| Program | Po co | Instalacja |
|---|---|---|
| Git for Windows | kod, Git Bash | `winget install Git.Git` |
| Node.js 22+ | interfejs | `winget install OpenJS.NodeJS.LTS` |
| Rust (MSVC) | aplikacja | `winget install Rustlang.Rustup` |
| Visual Studio Build Tools, „Desktop development with C++” | kompilator C++ | `winget install Microsoft.VisualStudio.2022.BuildTools`, potem zaznacz ten składnik w instalatorze |
| CMake | whisper.cpp | `winget install Kitware.CMake` |
| LLVM | libclang dla whisper-rs | `winget install LLVM.LLVM` |
| Vulkan SDK | GPU | `winget install KhronosGroup.VulkanSDK --version 1.4.363.1` (1.4.370.0 nie kompiluje shaderów whisper.cpp) |
| WebView2 | okno aplikacji | zwykle już jest w Windows |

Zainstaluj też sterownik karty ze strony producenta. Po instalacji otwórz nowy terminal.
Jeśli build nie widzi `libclang`, ustaw `LIBCLANG_PATH=C:\Program Files\LLVM\bin`.
Zmienna `VULKAN_SDK` musi być ustawiona.
Użyj krótkiej ścieżki, np. `C:\dev\SiloWhisper`. Długie ścieżki psują build whisper.cpp.
Ustaw też krótki folder budowania (raz, potem otwórz nowy terminal): `setx CARGO_TARGET_DIR C:\t`

## Pierwsze uruchomienie
```powershell
git clone https://github.com/hasz2k/SiloWhisper.git C:\dev\SiloWhisper
cd C:\dev\SiloWhisper
git switch feat/v0.4.5
npm ci
powershell -ExecutionPolicy Bypass -File scripts\fetch-llama.ps1
powershell -ExecutionPolicy Bypass -File scripts\build-diarize.ps1
npm run tauri dev
```

### Wersja release: flagi whisper.cpp
Crate `cmake` nadpisuje na MSVC flagi Release własnymi, bez `/O2`, i whisper.cpp liczy na procesorze około 10× wolniej
(tak wyszły wydania do 0.5.0). Przed `npm run tauri build` ustaw (beta: robi to `scripts\build-windows-beta.ps1`):
```powershell
$env:CARGO_TARGET_DIR = "C:\t"
$env:GGML_NATIVE = "OFF"
$env:CMAKE_C_FLAGS_RELEASE = "-MD -O2 -Ob2 -DNDEBUG"
$env:CMAKE_CXX_FLAGS_RELEASE = $env:CMAKE_C_FLAGS_RELEASE
cargo clean --release -p whisper-rs-sys --manifest-path src-tauri\Cargo.toml   # po zmianie flag
```
Bez tych flag `src-tauri/build.rs` przerywa kompilację release.

## Do zrobienia na Windowsie
- [x] Aplikacja się buduje i otwiera.
- [x] Pobieranie modelu Whisper i transkrypcja na GPU (pierwsza trwa kilka minut, bo sterownik przygotowuje shadery).
- [x] Asystent AI: llama-server startuje i działa.
- [x] Instalator NSIS: `npm run tauri build`, razem z bibliotekami Visual C++.
- [x] Nagrywanie dźwięku systemowego: `capture_windows.rs` (WASAPI).
- [ ] Nagrywanie z mikrofonu: kod jest, brak testu.
- [x] Pamięć RAM i VRAM w `system.rs`.
- [x] System, sesja, GPU i dźwięk w `diagnostics.rs`.
- [ ] Windows 11: brak testu.
- Instalator bez podpisu pokazuje ostrzeżenie SmartScreen (opisane w README).
