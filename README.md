<div align="center">

# SiloWhisper

**Local AI Transcription & Meeting Notes — 100% offline, private, on Windows, macOS and Linux**

*(formerly AI-transkrypt)*

[![Version](https://img.shields.io/badge/version-0.4.5-orange.svg)](https://github.com/hasz2k/SiloWhisper/releases)
[![License: AGPL v3](https://img.shields.io/badge/License-AGPL_v3-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS%20(Apple%20Silicon)%20%7C%20Windows%20(x64)-lightgrey.svg)](#-installation)
[![PayPal](https://img.shields.io/badge/PayPal-Support%20the%20project-00457C?logo=paypal&logoColor=white)](https://paypal.me/hasz2k)

[English](#-english) · [Polski](#-polski)

<!-- Add a screenshot or GIF here, e.g.: ![SiloWhisper](docs/screenshot.png) -->

</div>

---

## 🇬🇧 English

### Table of contents

- [Why SiloWhisper?](#why-silowhisper)
- [Features](#-features)
- [How does it compare?](#how-does-it-compare)
- [FAQ](#faq)
- [Installation](#-installation)
- [Usage](#-usage)
- [Building from source](#%EF%B8%8F-building-from-source)
- [Tech stack](#-tech-stack)
- [Roadmap](#%EF%B8%8F-roadmap)
- [Reporting bugs](#-reporting-bugs)
- [Support the project](#-support-the-project)
- [License](#-license)

### Why SiloWhisper?

SiloWhisper is a free, open-source desktop app for **offline transcription** and **meeting notes**. It turns recordings, video files, system audio and your microphone into text with **Whisper**, and a **local LLM** writes summaries and action items: **no cloud**, no accounts, no uploads. A private, offline alternative to Otter.ai, MacWhisper and Granola.

Most transcription tools send your recordings to someone else's server. SiloWhisper runs **whisper.cpp** (via `whisper-rs`) directly on your machine, so interviews, meetings and lectures stay on your computer. It uses **Vulkan** (with a CPU fallback) on Linux and Windows and **Metal** on macOS for native hardware acceleration — no CUDA, Python, PyTorch, subscriptions or API keys required. An optional offline **AI assistant** turns transcripts into summaries, action items or a cleaned-up text, also without leaving your computer.

### ✨ Features

| | |
|---|---|
| 🔒 **100% local** | Audio files and transcripts never leave your machine. |
| ⚡ **Native GPU acceleration** | Fast inference via **Vulkan** on Linux (AMD/Intel, with CPU fallback; NVIDIA should work via Vulkan but is **not tested yet**), **Metal** on macOS (Apple Silicon) and **Vulkan** on Windows. |
| 🎧 **System audio & microphone capture** | Record desktop audio (online meetings, browser, lectures) with one click. **Linux:** choose between system audio and microphone via PipeWire `pw-record` / `pactl`. **macOS:** native `ScreenCaptureKit` for system audio (macOS 13.0+, no virtual audio drivers needed) and CoreAudio for the microphone. **Windows:** WASAPI (system audio from any output device, or a microphone). |
| 🧠 **Built-in model manager** | Download, switch and delete Whisper GGML models (`tiny`, `base`, `small`, `medium`, `large-v3-turbo`) and AI models right inside the app. On first launch, a setup screen shows how much memory your computer has and which models fit. |
| 🤖 **Offline AI assistant** | **Summary**, **Decisions & action items** and **Text cleanup** for any transcript, streamed live. Runs on a bundled **llama.cpp** (`llama-server`) with GGUF models (**Qwen 2.5** 3B / 7B, Polish **Bielik** 4.5B / 11B), or on your local **Ollama** if it is running. Export the result to **Markdown/TXT** or **PDF**. |
| 🎞️ **Wide format support** | `.wav` `.mp3` `.flac` `.ogg` `.m4a` `.mp4` `.mkv` `.webm`, decoded and resampled to 16 kHz mono in pure Rust. |
| ⏱️ **Timestamps & multi-format export** | Timestamped transcript view and export to **TXT**, **SRT**, **VTT**, **DOCX** or **PDF** (full Unicode / Polish diacritics support). |
| 🗣️ **Speaker recognition** | Labels who is speaking, fully offline. Two small models are downloaded the first time you turn it on. When you record microphone and system audio together, your voice and the other side are labeled separately. |
| 📚 **History, queue & vocabulary** | Searchable transcript history stored on your computer, a queue for many files or a whole folder, and a vocabulary for names and terms. |
| 🔄 **Automatic updates** | The app tells you about a new version and installs it after you click. Does not apply to the `.tar.gz` package. |
| 🌍 **Bilingual UI** | Interface language (Polish / English) is detected automatically from your OS. Recognition language: Polish, English or Auto. |
| 🛑 **Task cancellation** | Stop a running transcription at any time. |
| 🧪 **Opt-in diagnostics** | Copy an environment report (no recording content) to the clipboard and open a GitHub issue in one click. |

### How does it compare?

| | SiloWhisper | Otter.ai | MacWhisper | Granola |
|---|---|---|---|---|
| Transcription works offline | ✅ | ❌ (cloud) | ✅ | ❌ (cloud) |
| AI summaries without the cloud | ✅ (llama.cpp / Ollama) | ❌ | ❌ (cloud AI providers) | ❌ |
| Native app on Windows, macOS and Linux | ✅ all three | ❌ (web and mobile) | ❌ macOS only | ❌ no Linux |
| Open source | ✅ AGPL-3.0 | ❌ | ❌ | ❌ |

<sub>Based on each product's public pages, December 2026. Something out of date? Please open an issue.</sub>

### FAQ

**Does SiloWhisper send my audio to the cloud?**
No. Transcription (whisper.cpp) and the AI assistant (llama.cpp or your local Ollama) run on your computer. The internet is used only to download the app and the models you choose, and at startup to check GitHub for a new version (no recordings or transcripts are sent).

**Which languages does it support?**
The interface is in English and Polish. Speech recognition is set to Polish, English or Auto.

**Does it work on Windows 11, Apple Silicon and Linux?**
Linux (x86_64) and macOS 13+ on Apple Silicon are supported. Windows 10 and 11 (x64) are supported; so far it has been tested on Windows 10, and Windows 11 tests are pending.

**Is it free?**
Yes. The app is free and open source under AGPL-3.0.

### 📦 Installation

> Available for **Linux**, **macOS (Apple Silicon)** and, from **v0.4.0**, **Windows (x64)**.

Download the latest release (**v0.4.5**) from **[Releases](https://github.com/hasz2k/SiloWhisper/releases)**.

#### 🐧 Linux

Tested on CachyOS / Arch, Debian and Fedora.

**Runtime requirements:**
- **glibc 2.39 or newer**: Ubuntu 24.04, Debian 13, Fedora 40 or newer, and up-to-date Arch-based systems
- **A processor with AVX2** (most PCs since about 2013)
- **PipeWire** with `pw-record` (package `pipewire` on Arch, `pipewire-utils` or equivalent elsewhere), required for audio capture
- **`pactl`** (package `libpulse` on Arch, `pulseaudio-utils` on Debian/Ubuntu/Fedora), used to list and select audio sources
- **`webkit2gtk-4.1`**
- **Vulkan drivers**, e.g. `vulkan-radeon` / `vulkan-intel` (Arch) or `mesa-vulkan-drivers` (Debian/Fedora) for AMD/Intel — without them the app falls back to CPU

> ⚠️ **NVIDIA GPUs have not been tested yet.** If you run SiloWhisper on an NVIDIA card, please share your results (working or not) in [GitHub Issues](https://github.com/hasz2k/SiloWhisper/issues), ideally with the built-in diagnostics report.

**Tarball (x86_64, any distro):**

```bash
tar -xzf silowhisper-0.4.5-linux-x86_64.tar.gz
./silowhisper
```

**AppImage:**

```bash
chmod +x SiloWhisper_0.4.5_amd64.AppImage
./SiloWhisper_0.4.5_amd64.AppImage
```

**Debian / Ubuntu:**

```bash
sudo apt install ./SiloWhisper_0.4.5_amd64.deb
```

**Fedora:**

```bash
sudo dnf install ./SiloWhisper-0.4.5-1.x86_64.rpm
```

#### 🍎 macOS (Apple Silicon)

**Requirements:**
- **macOS 13.0 (Ventura)** or later on **Apple Silicon (`arm64` — M1 / M2 / M3 / M4)**. The built-in AI assistant needs macOS 13.3 or later.

Download `SiloWhisper_0.4.5_aarch64.dmg` from **[Releases](https://github.com/hasz2k/SiloWhisper/releases)**, drag **SiloWhisper.app** to `/Applications`, and run:

```bash
xattr -cr /Applications/SiloWhisper.app
```

> ℹ️ Because the release binary is ad-hoc signed, removing the Gatekeeper quarantine attribute (`xattr -cr`) is required before the first launch. To capture system audio, grant **Screen & System Audio Recording** permission in *System Settings → Privacy & Security*.

> ⚠️ **Upgrading from ai-transkrypt (v0.4.0 or older):** quit the app and delete `/Applications/ai-transkrypt.app` before you install SiloWhisper. Your models and settings stay, because they are stored outside the app. If both apps are in `/Applications`, macOS can open the old one instead of SiloWhisper, for example from the Dock or after granting a permission. You may need to grant the **Screen & System Audio Recording** permission again.

#### 🪟 Windows (x64)

Tested on Windows 10 Pro 22H2 (x64) with an AMD Radeon RX 5500 XT. Windows 11 has not been tested yet.

**What the package needs:**
- **Windows 10 or Windows 11, 64-bit (x64).** Windows on ARM is not supported.
- **A graphics card with a Vulkan driver. This is required.** The app loads `vulkan-1.dll`, which comes with the normal graphics driver from AMD, NVIDIA or Intel. Without it the app does not start. If the app does not open, update your graphics driver first. NVIDIA cards have not been tested yet.
- **Microsoft Edge WebView2 Runtime.** Windows 11 and an up-to-date Windows 10 already have it. If it is missing, the installer downloads it, so the first installation needs an internet connection.
- **About 170 MB of disk space** for the app, plus the Whisper models you download (for example `small` is 465 MB).

**What the package does not need:**
- **No administrator rights.** The app installs for the current user into `%LOCALAPPDATA%\SiloWhisper`.
- **No Visual C++ Redistributable.** The required Microsoft runtime files (`msvcp140.dll`, `vcruntime140.dll`, `vcruntime140_1.dll`) are installed next to the app.
- **No CUDA, Python or extra audio drivers.**

**Installation:**

1. Download `SiloWhisper_0.4.5_x64-setup.exe` from **[Releases](https://github.com/hasz2k/SiloWhisper/releases)**.
2. Run it. Windows shows **"Windows protected your PC"** (SmartScreen) because the installer is not code-signed. Click **More info**, then **Run anyway**.
3. Start **SiloWhisper** from the Start menu.

To uninstall, use *Settings → Apps → Installed apps → SiloWhisper*.

> ⚠️ **Upgrading from ai-transkrypt (v0.4.0 or older):** the SiloWhisper installer does not remove the old app, so *Installed apps* lists both. After you install SiloWhisper, uninstall **ai-transkrypt** there. If the uninstaller offers to delete the application data, leave that box **unchecked**: SiloWhisper uses the same models and settings.

> ℹ️ The **first transcription can take a few minutes**, because the graphics driver prepares the GPU code once. Later transcriptions are much faster.
>
> ℹ️ Recording **system audio** works with any output device. **Microphone recording** works too (tested with USB and Bluetooth headsets).

Whisper and AI models are downloaded through the built-in model manager into your user data directory (`models/` subfolder). Only the download needs an internet connection; after that, transcription and the AI assistant run fully offline. At startup the app also asks GitHub whether a new version is available; without internet it skips this check.

### 🎙️ Usage

1. Launch the app. The setup screen shows which models fit your computer: download a Whisper model (e.g. `small` or `large-v3-turbo`) and, optionally, an AI model. You can switch or delete models later in the **model manager**.
2. Choose the recognition language: **Polish**, **English** or **Auto**.
3. Either **open a file** (audio or video) or **record audio** with one click. Pick the source first: **system audio**, **microphone** or both at once.
4. Start the transcription. You can cancel it at any time.
5. Review the timestamped result and export it to **`.txt`**, **`.srt`**, **`.vtt`**, **`.docx`** or **`.pdf`**.
6. Optionally, open the **AI assistant** to get a summary, a list of decisions and action items, or a cleaned-up text, and export it to `.md` / `.txt` or `.pdf`.

### 🛠️ Building from source

#### Development requirements

- **Node.js ≥ 20** and **npm**
- **Rust** (stable toolchain via [rustup](https://rustup.rs): `cargo`, `rustc`)
- **Linux dependencies:** `webkit2gtk-4.1`, `openssl`, `libappindicator-gtk3` / `libayatana-appindicator`, `librsvg`, `pipewire`, `cmake`, `clang`, `shaderc` / Vulkan headers
- **macOS dependencies:** **Xcode Command Line Tools** (macOS 13.0+ SDK) and `cmake`
- **Windows dependencies:** **Visual Studio 2022 Build Tools** with the *Desktop development with C++* workload (MSVC and Windows SDK), the Rust toolchain `stable-x86_64-pc-windows-msvc`, the **[Vulkan SDK](https://vulkan.lunarg.com/sdk/home)** (sets `VULKAN_SDK`), **CMake** and **LLVM** (set `LIBCLANG_PATH`, e.g. `C:\Program Files\LLVM\bin`)

**Arch / CachyOS:**

```bash
sudo pacman -S --needed base-devel webkit2gtk-4.1 openssl libappindicator-gtk3 librsvg pipewire clang cmake
```

#### Run in development mode

```bash
git clone https://github.com/hasz2k/SiloWhisper.git
cd SiloWhisper
npm install
./scripts/fetch-llama.sh   # llama-server sidecar for the AI assistant (Vulkan / Metal)
./scripts/build-diarize.sh # speaker recognition sidecar (sherpa-onnx)
npm run tauri dev
```

`scripts/fetch-llama.sh` downloads the official llama.cpp release for your platform into `src-tauri/binaries/` and `src-tauri/resources/llama-libs/` (both git-ignored). It is required before `tauri dev` / `tauri build`. `scripts/build-diarize.sh` builds the speaker recognition helper from `sidecars/diarize` into `src-tauri/binaries/` (also required).

**Windows (PowerShell):**

```powershell
winget install Kitware.CMake LLVM.LLVM
git clone https://github.com/hasz2k/SiloWhisper.git
cd SiloWhisper
$env:CARGO_TARGET_DIR = "C:\t"   # short path: MSVC fails on paths longer than about 260 characters
npm install
powershell -ExecutionPolicy Bypass -File scripts\fetch-llama.ps1
powershell -ExecutionPolicy Bypass -File scripts\build-diarize.ps1
npm run tauri dev
```

On Windows, `scripts/fetch-llama.ps1` also copies the Visual C++ runtime DLLs from your Visual Studio installation into `src-tauri/resources/vcruntime/` (git-ignored), so the installer can ship them.

#### Production build

```bash
npm run tauri build
```

The packages are written to `src-tauri/target/release/bundle/`. On Windows, with `CARGO_TARGET_DIR` set as above, the installer is in `C:\t\release\bundle\nsis\`.

### 🧰 Tech stack

| Layer | Technology |
|---|---|
| Desktop shell | [Tauri v2](https://tauri.app) |
| Frontend | React 19 |
| Backend | Rust |
| Speech recognition | [whisper-rs](https://github.com/tazz4843/whisper-rs) / [whisper.cpp](https://github.com/ggerganov/whisper.cpp) + Vulkan / CPU (Linux) / Metal (macOS) / Vulkan (Windows) |
| Audio capture | PipeWire `pw-record` + `pactl` (Linux) / `ScreenCaptureKit` (macOS) / WASAPI via `cpal` (Windows) |
| AI assistant | [llama.cpp](https://github.com/ggml-org/llama.cpp) `llama-server` sidecar (Vulkan / Metal) or local [Ollama](https://ollama.com) |

### 🗺️ Roadmap

SiloWhisper follows an **Open Core** model: the core desktop app stays free and open source under AGPL-3.0.

- [x] **Phase 1 — v0.1.x-beta: Core MVP & stabilization**
  - [x] Local transcription of audio/video files (whisper.cpp + Vulkan / Metal)
  - [x] System audio capture via PipeWire (Linux) and ScreenCaptureKit (macOS)
  - [x] macOS Apple Silicon (`.app` / `.dmg`) port
  - [x] TXT and PDF export
  - [x] Task cancellation
  - [x] Opt-in diagnostics
- [x] **Phase 2 — v0.2.0: Open source expansion**
  - [x] Automatic UI language detection based on OS locale (`pl` / `en` fallback)
  - [x] In-app Whisper model manager (`tiny`, `base`, `small`, `medium`, `large-v3-turbo`)
  - [x] Timestamps and `.srt` / `.vtt` subtitle export
  - [x] Audio source selector on Linux (system audio vs. microphone)
  - [x] Additional Linux packages: `.rpm` and `.tar.gz`
- [x] **Phase 3 — v0.3.x: Offline AI assistant**
  - [x] Summaries, decisions & action items and text cleanup, fully local (llama.cpp sidecar or Ollama)
  - [x] AI model manager with Qwen 2.5 and Polish Bielik models
  - [x] First-launch model selection based on available RAM / VRAM
- [x] **Phase 4 — v0.4.0: Windows**
  - [x] Official Windows (x64) installer with Vulkan acceleration
  - [x] System audio and microphone capture via WASAPI
  - [x] Microphone capture on macOS (CoreAudio)
- [x] **Phase 5 — v0.4.5: Meetings & library**
  - [x] Record microphone and system audio at the same time
  - [x] Speaker diarization
  - [x] Transcript history with search
  - [x] Queue of many files
  - [x] Vocabulary for names and terms
  - [x] Word-level timestamps
  - [x] DOCX export
  - [x] Automatic updates

### 🐛 Reporting bugs

Please open an issue on **[GitHub Issues](https://github.com/hasz2k/SiloWhisper/issues)**. Use the built-in **diagnostics** button to copy your environment report (OS, kernel, desktop session, GPU, audio server, model status) and paste it into the issue. The report never includes your recordings or transcripts.

### ☕ Support the project

If SiloWhisper saves you time and you'd like to support its open-source development :

👉 **[Donate via PayPal](https://paypal.me/hasz2k)**

### 📄 License

The open-source edition is licensed under the **GNU Affero General Public License v3.0 (AGPL-3.0)**. See [LICENSE](LICENSE) for details.

---

## 🇵🇱 Polski

*(wcześniej AI-transkrypt)*

### Spis treści

- [Dlaczego SiloWhisper?](#dlaczego-silowhisper)
- [Funkcje](#-funkcje)
- [Instalacja](#-instalacja)
- [Jak używać](#%EF%B8%8F-jak-używać)
- [Budowanie ze źródeł](#%EF%B8%8F-budowanie-ze-źródeł)
- [Technologie](#-technologie)
- [Plan rozwoju](#%EF%B8%8F-plan-rozwoju)
- [Zgłaszanie błędów](#-zgłaszanie-błędów)
- [Wsparcie projektu](#-wsparcie-projektu)
- [Licencja](#-licencja)

### Dlaczego SiloWhisper?

Większość narzędzi do transkrypcji wysyła nagrania na cudzy serwer. SiloWhisper uruchamia **whisper.cpp** (przez `whisper-rs`) bezpośrednio na Twoim komputerze, więc wywiady, spotkania i wykłady nigdzie nie wychodzą. Akceleracja sprzętowa działa natywnie przez **Vulkan** (z awaryjnym trybem CPU) na Linuxie i Windows oraz **Metal** na macOS, więc nie potrzebujesz CUDA, Pythona, PyTorcha, subskrypcji ani kluczy API. Opcjonalny **asystent AI** działa offline i robi z transkrypcji streszczenie, listę zadań albo zredagowany tekst, też bez wysyłania czegokolwiek z komputera.

### ✨ Funkcje

| | |
|---|---|
| 🔒 **100% lokalnie** | Nagrania i wygenerowany tekst nigdy nie opuszczają Twojego komputera. |
| ⚡ **Natywna akceleracja GPU** | Szybka transkrypcja przez **Vulkan** na Linuxie (AMD i Intel, z awaryjnym trybem CPU; NVIDIA powinna działać przez Vulkan, ale **nie była jeszcze testowana**), **Metal** na macOS (Apple Silicon) oraz **Vulkan** na Windows. |
| 🎧 **Nagrywanie dźwięku systemowego i mikrofonu** | Nagrywanie prosto z wyjścia audio (spotkania online, przeglądarka, wykłady) jednym kliknięciem. **Linux:** wybór między dźwiękiem systemowym a mikrofonem przez PipeWire `pw-record` / `pactl`. **macOS:** natywne `ScreenCaptureKit` dla dźwięku systemowego (macOS 13.0+, bez wirtualnych sterowników audio) i CoreAudio dla mikrofonu. **Windows:** WASAPI (dźwięk systemowy z dowolnego wyjścia albo mikrofon). |
| 🧠 **Wbudowany menedżer modeli** | Pobieranie, przełączanie i usuwanie modeli Whisper GGML (`tiny`, `base`, `small`, `medium`, `large-v3-turbo`) i modeli AI bezpośrednio w aplikacji. Przy pierwszym uruchomieniu ekran wyboru pokazuje, ile pamięci ma komputer i które modele się zmieszczą. |
| 🤖 **Asystent AI offline** | **Streszczenie**, **Decyzje i zadania** oraz **Redakcja tekstu** dla każdej transkrypcji, z odpowiedzią na żywo. Działa na wbudowanym **llama.cpp** (`llama-server`) z modelami GGUF (**Qwen 2.5** 3B / 7B, polski **Bielik** 4.5B / 11B) albo na Twojej lokalnej **Ollamie**, jeśli jest uruchomiona. Wynik eksportujesz do **Markdown/TXT** lub **PDF**. |
| 🎞️ **Wiele formatów** | `.wav` `.mp3` `.flac` `.ogg` `.m4a` `.mp4` `.mkv` `.webm`, dekodowanie i resampling do 16 kHz mono w czystym Ruście. |
| ⏱️ **Znaczniki czasu i eksport wieloformatowy** | Podgląd transkrypcji ze znacznikami czasu i eksport do **TXT**, **SRT**, **VTT**, **DOCX** lub **PDF** (z pełną obsługą polskich znaków). |
| 🗣️ **Rozpoznawanie mówców** | Podpisuje, kto mówi, w pełni offline. Dwa małe modele pobierają się przy pierwszym włączeniu. Gdy nagrywasz mikrofon i dźwięk systemowy naraz, Twój głos i druga strona są podpisane osobno. |
| 📚 **Historia, kolejka i słownik** | Historia transkrypcji z wyszukiwaniem, zapisana na Twoim komputerze, kolejka wielu plików lub całego folderu oraz słownik nazw i terminów. |
| 🔄 **Automatyczne aktualizacje** | Aplikacja informuje o nowej wersji i instaluje ją po kliknięciu. Nie dotyczy paczki `.tar.gz`. |
| 🌍 **Dwujęzyczny interfejs** | Język interfejsu (polski / angielski) jest wykrywany automatycznie na podstawie ustawień systemu. Język rozpoznawania: polski, angielski lub automatyczny. |
| 🛑 **Anulowanie zadań** | Trwającą transkrypcję możesz przerwać w dowolnym momencie. |
| 🧪 **Diagnostyka (opt-in)** | Kopiowanie raportu środowiska (bez treści nagrań) do schowka i zgłaszanie błędu na GitHubie jednym kliknięciem. |

### 📦 Instalacja

> Dostępne dla systemów **Linux**, **macOS (Apple Silicon)** oraz, od wersji **v0.4.0**, **Windows (x64)**.

Pobierz najnowsze wydanie (**v0.4.5**) z zakładki **[Releases](https://github.com/hasz2k/SiloWhisper/releases)**.

#### 🐧 Linux

Testowane na CachyOS / Arch, Debianie i Fedorze.

**Wymagania systemowe:**
- **glibc 2.39 lub nowszy**: Ubuntu 24.04, Debian 13, Fedora 40 lub nowsze oraz aktualne systemy oparte na Archu
- **Procesor z AVX2** (większość komputerów od około 2013 roku)
- **PipeWire** z narzędziem `pw-record` (pakiet `pipewire` na Archu, `pipewire-utils` lub odpowiednik w innych dystrybucjach), potrzebne do nagrywania dźwięku
- **`pactl`** (pakiet `libpulse` na Archu, `pulseaudio-utils` na Debianie/Ubuntu/Fedorze), służy do wykrywania i wyboru źródeł dźwięku
- **`webkit2gtk-4.1`**
- **Sterowniki Vulkan**, np. `vulkan-radeon` / `vulkan-intel` (Arch) lub `mesa-vulkan-drivers` (Debian/Fedora) dla AMD/Intel — bez nich aplikacja przełącza się na CPU

> ⚠️ **Karty NVIDIA nie były jeszcze testowane.** Jeśli uruchamiasz SiloWhisper na karcie NVIDIA, podziel się wynikiem (działa czy nie) w [GitHub Issues](https://github.com/hasz2k/SiloWhisper/issues), najlepiej z dołączonym raportem diagnostycznym.

**Archiwum (x86_64, dowolna dystrybucja):**

```bash
tar -xzf silowhisper-0.4.5-linux-x86_64.tar.gz
./silowhisper
```

**AppImage:**

```bash
chmod +x SiloWhisper_0.4.5_amd64.AppImage
./SiloWhisper_0.4.5_amd64.AppImage
```

**Debian / Ubuntu:**

```bash
sudo apt install ./SiloWhisper_0.4.5_amd64.deb
```

**Fedora:**

```bash
sudo dnf install ./SiloWhisper-0.4.5-1.x86_64.rpm
```

#### 🍎 macOS (Apple Silicon)

**Wymagania:**
- **macOS 13.0 (Ventura)** lub nowszy na **Apple Silicon (`arm64` — M1 / M2 / M3 / M4)**. Wbudowany asystent AI wymaga macOS 13.3 lub nowszego.

Pobierz plik `SiloWhisper_0.4.5_aarch64.dmg` z zakładki **[Releases](https://github.com/hasz2k/SiloWhisper/releases)**, przeciągnij **SiloWhisper.app** do `/Applications`, a następnie usuń flagę kwarantanny Gatekeepera w Terminalu:

```bash
xattr -cr /Applications/SiloWhisper.app
```

> ℹ️ Ponieważ paczka nie jest podpisana płatnym certyfikatem Apple Developer ID, przed pierwszym uruchomieniem należy zdjąć atrybut kwarantanny (`xattr -cr`). Aby nagrywać dźwięk systemowy, zezwól na dostęp w *Ustawienia systemowe → Prywatność i ochrona → Nagrywanie ekranu i dźwięku systemowego*.

> ⚠️ **Aktualizacja z ai-transkrypt (v0.4.0 lub starszej):** zamknij aplikację i usuń `/Applications/ai-transkrypt.app` przed instalacją SiloWhisper. Modele i ustawienia zostaną, bo są zapisane poza aplikacją. Jeśli w `/Applications` są obie aplikacje, macOS może otworzyć starą zamiast SiloWhisper, np. z Docka albo po nadaniu uprawnienia. Uprawnienie **Nagrywanie ekranu i dźwięku systemowego** może trzeba nadać od nowa.

#### 🪟 Windows (x64)

Testowane na Windows 10 Pro 22H2 (x64) z kartą AMD Radeon RX 5500 XT. Windows 11 nie był jeszcze testowany.

**Czego wymaga paczka:**
- **Windows 10 lub Windows 11, 64-bitowy (x64).** Windows na procesorach ARM nie jest obsługiwany.
- **Karta graficzna ze sterownikiem Vulkan. To wymóg obowiązkowy.** Aplikacja wczytuje plik `vulkan-1.dll`, który instaluje się razem ze zwykłym sterownikiem karty od AMD, NVIDII lub Intela. Bez niego aplikacja się nie uruchomi. Jeśli aplikacja się nie otwiera, najpierw zaktualizuj sterownik karty graficznej. Karty NVIDIA nie były jeszcze testowane.
- **Microsoft Edge WebView2 Runtime.** Windows 11 i zaktualizowany Windows 10 mają go już w systemie. Jeśli go brakuje, instalator sam go pobierze, więc przy pierwszej instalacji potrzebny jest internet.
- **Około 170 MB miejsca na dysku** na aplikację oraz miejsce na pobrane modele Whisper (np. `small` zajmuje 465 MB).

**Czego paczka nie wymaga:**
- **Uprawnień administratora.** Aplikacja instaluje się dla bieżącego użytkownika w `%LOCALAPPDATA%\SiloWhisper`.
- **Pakietu Visual C++ Redistributable.** Potrzebne pliki Microsoftu (`msvcp140.dll`, `vcruntime140.dll`, `vcruntime140_1.dll`) instalują się razem z aplikacją.
- **CUDA, Pythona ani dodatkowych sterowników audio.**

**Instalacja:**

1. Pobierz plik `SiloWhisper_0.4.5_x64-setup.exe` z zakładki **[Releases](https://github.com/hasz2k/SiloWhisper/releases)**.
2. Uruchom go. Windows pokaże komunikat **„System Windows ochronił ten komputer”** (SmartScreen), bo instalator nie jest podpisany certyfikatem. Kliknij **Więcej informacji**, a potem **Uruchom mimo to**.
3. Uruchom **SiloWhisper** z menu Start.

Odinstalowanie: *Ustawienia → Aplikacje → Zainstalowane aplikacje → SiloWhisper*.

> ⚠️ **Aktualizacja z ai-transkrypt (v0.4.0 lub starszej):** instalator SiloWhisper nie usuwa starej aplikacji, więc w *Zainstalowanych aplikacjach* widać obie. Po instalacji SiloWhisper odinstaluj tam **ai-transkrypt**. Jeśli deinstalator zaproponuje usunięcie danych aplikacji, **nie zaznaczaj** tego pola: SiloWhisper korzysta z tych samych modeli i ustawień.

> ℹ️ **Pierwsza transkrypcja może potrwać kilka minut**, bo sterownik karty graficznej jednorazowo przygotowuje kod dla GPU. Kolejne transkrypcje są dużo szybsze.
>
> ℹ️ Nagrywanie **dźwięku systemowego** działa z każdym urządzeniem wyjściowym. **Nagrywanie z mikrofonu** też działa (testowane ze słuchawkami USB i Bluetooth).

Modele Whisper i modele AI pobierasz przez wbudowany menedżer modeli do katalogu danych użytkownika (podfolder `models/`). Internet jest potrzebny tylko do pobrania modelu. Potem transkrypcja i asystent AI działają w pełni offline. Przy starcie aplikacja pyta też GitHuba, czy jest nowa wersja; bez internetu pomija to sprawdzenie.

### 🎙️ Jak używać

1. Uruchom aplikację. Ekran wyboru pokaże, które modele pasują do Twojego komputera: pobierz model Whisper (np. `small` lub `large-v3-turbo`) i opcjonalnie model AI. Później możesz je przełączać lub usuwać w **menedżerze modeli**.
2. Wybierz język rozpoznawania: **polski**, **angielski** lub **automatyczny**.
3. **Otwórz plik** (audio lub wideo) albo **nagraj dźwięk** jednym kliknięciem. Najpierw wybierz źródło: **dźwięk systemowy**, **mikrofon** albo oba naraz.
4. Uruchom transkrypcję. W każdej chwili możesz ją anulować.
5. Przejrzyj wynik ze znacznikami czasu i wyeksportuj go do **`.txt`**, **`.srt`**, **`.vtt`**, **`.docx`** lub **`.pdf`**.
6. Opcjonalnie otwórz **asystenta AI**, żeby dostać streszczenie, listę decyzji i zadań albo zredagowany tekst, i wyeksportuj wynik do `.md` / `.txt` lub `.pdf`.

### 🛠️ Budowanie ze źródeł

#### Wymagania deweloperskie

- **Node.js ≥ 20** oraz **npm**
- **Rust** (stabilny toolchain przez [rustup](https://rustup.rs): `cargo`, `rustc`)
- **Zależności systemowe Linux:** `webkit2gtk-4.1`, `openssl`, `libappindicator-gtk3` / `libayatana-appindicator`, `librsvg`, `pipewire`, `cmake`, `clang`, `shaderc` / nagłówki Vulkan
- **Zależności systemowe macOS:** **Xcode Command Line Tools** (SDK macOS 13.0+) oraz `cmake`
- **Zależności systemowe Windows:** **Visual Studio 2022 Build Tools** z pakietem *Programowanie aplikacji klasycznych w języku C++* (MSVC i Windows SDK), toolchain Rusta `stable-x86_64-pc-windows-msvc`, **[Vulkan SDK](https://vulkan.lunarg.com/sdk/home)** (ustawia `VULKAN_SDK`), **CMake** oraz **LLVM** (ustaw `LIBCLANG_PATH`, np. `C:\Program Files\LLVM\bin`)

**Arch / CachyOS:**

```bash
sudo pacman -S --needed base-devel webkit2gtk-4.1 openssl libappindicator-gtk3 librsvg pipewire clang cmake
```

#### Uruchomienie w trybie deweloperskim

```bash
git clone https://github.com/hasz2k/SiloWhisper.git
cd SiloWhisper
npm install
./scripts/fetch-llama.sh   # sidecar llama-server dla asystenta AI (Vulkan / Metal)
./scripts/build-diarize.sh # sidecar rozpoznawania mówców (sherpa-onnx)
npm run tauri dev
```

`scripts/fetch-llama.sh` pobiera oficjalne wydanie llama.cpp dla Twojej platformy do `src-tauri/binaries/` i `src-tauri/resources/llama-libs/` (oba katalogi są w `.gitignore`). Trzeba go uruchomić przed `tauri dev` / `tauri build`. `scripts/build-diarize.sh` buduje program rozpoznawania mówców z `sidecars/diarize` do `src-tauri/binaries/` (też wymagany).

**Windows (PowerShell):**

```powershell
winget install Kitware.CMake LLVM.LLVM
git clone https://github.com/hasz2k/SiloWhisper.git
cd SiloWhisper
$env:CARGO_TARGET_DIR = "C:\t"   # krótka ścieżka: MSVC nie radzi sobie ze ścieżkami dłuższymi niż ok. 260 znaków
npm install
powershell -ExecutionPolicy Bypass -File scripts\fetch-llama.ps1
powershell -ExecutionPolicy Bypass -File scripts\build-diarize.ps1
npm run tauri dev
```

Na Windows `scripts/fetch-llama.ps1` kopiuje też biblioteki Visual C++ z Twojej instalacji Visual Studio do `src-tauri/resources/vcruntime/` (katalog w `.gitignore`), żeby instalator mógł je dołączyć.

#### Budowanie paczki produkcyjnej

```bash
npm run tauri build
```

Gotowe paczki trafiają do `src-tauri/target/release/bundle/`. Na Windows, przy ustawionym jak wyżej `CARGO_TARGET_DIR`, instalator jest w `C:\t\release\bundle\nsis\`.

### 🧰 Technologie

| Warstwa | Technologia |
|---|---|
| Aplikacja desktopowa | [Tauri v2](https://tauri.app) |
| Frontend | React 19 |
| Backend | Rust |
| Rozpoznawanie mowy | [whisper-rs](https://github.com/tazz4843/whisper-rs) / [whisper.cpp](https://github.com/ggerganov/whisper.cpp) + Vulkan / CPU (Linux) / Metal (macOS) / Vulkan (Windows) |
| Przechwytywanie dźwięku | PipeWire `pw-record` + `pactl` (Linux) / `ScreenCaptureKit` (macOS) / WASAPI przez `cpal` (Windows) |
| Asystent AI | sidecar [llama.cpp](https://github.com/ggml-org/llama.cpp) `llama-server` (Vulkan / Metal) albo lokalna [Ollama](https://ollama.com) |

### 🗺️ Plan rozwoju

Projekt rozwijany jest w modelu **Open Core**: podstawowa wersja desktopowa pozostaje darmowa i otwarta na licencji AGPL-3.0.

- [x] **Faza 1 — v0.1.x-beta: fundamenty i stabilizacja**
  - [x] Lokalna transkrypcja plików audio/wideo (whisper.cpp + Vulkan / Metal)
  - [x] Nagrywanie dźwięku systemowego przez PipeWire (Linux) oraz ScreenCaptureKit (macOS)
  - [x] Port na macOS Apple Silicon (`.app` / `.dmg`)
  - [x] Eksport do TXT i PDF
  - [x] Anulowanie zadań w trakcie
  - [x] Raporty diagnostyczne (opt-in)
- [x] **Faza 2 — v0.2.0: rozszerzenie wersji Open Source**
  - [x] Automatyczne wykrywanie języka interfejsu na podstawie ustawień systemu (`pl` / `en`)
  - [x] Menedżer modeli Whisper w interfejsie (`tiny`, `base`, `small`, `medium`, `large-v3-turbo`)
  - [x] Znaczniki czasu i eksport napisów `.srt` / `.vtt`
  - [x] Wybór źródła dźwięku na Linuxie (dźwięk systemowy albo mikrofon)
  - [x] Dodatkowe paczki dla Linuxa: `.rpm` i `.tar.gz`
- [x] **Faza 3 — v0.3.x: asystent AI offline**
  - [x] Streszczenia, decyzje i zadania oraz redakcja tekstu, w pełni lokalnie (sidecar llama.cpp albo Ollama)
  - [x] Menedżer modeli AI z modelami Qwen 2.5 i polskim Bielikiem
  - [x] Wybór modeli przy pierwszym uruchomieniu na podstawie dostępnej pamięci RAM / VRAM
- [x] **Faza 4 — v0.4.0: Windows**
  - [x] Oficjalny instalator dla Windows (x64) z akceleracją Vulkan
  - [x] Nagrywanie dźwięku systemowego i mikrofonu przez WASAPI
  - [x] Nagrywanie z mikrofonu na macOS (CoreAudio)
- [x] **Faza 5 — v0.4.5: spotkania i biblioteka**
  - [x] Nagrywanie mikrofonu i dźwięku systemowego naraz
  - [x] Rozpoznawanie mówców (diaryzacja)
  - [x] Historia transkrypcji z wyszukiwaniem
  - [x] Kolejka wielu plików
  - [x] Słownik nazw i terminów
  - [x] Znaczniki czasu dla pojedynczych słów
  - [x] Eksport DOCX
  - [x] Automatyczne aktualizacje

### 🐛 Zgłaszanie błędów

Zgłoś problem w **[GitHub Issues](https://github.com/hasz2k/SiloWhisper/issues)**. Użyj wbudowanego przycisku **diagnostyki**, żeby skopiować raport środowiska (system, jądro, sesja graficzna, GPU, serwer audio, stan modelu), i wklej go do zgłoszenia. Raport nigdy nie zawiera nagrań ani transkrypcji.

### ☕ Wsparcie projektu

Jeśli aplikacja oszczędza Ci czas i chcesz wesprzeć dalszy rozwój wersji Open Source :

👉 **[Wesprzyj przez PayPal](https://paypal.me/hasz2k)**

### 📄 Licencja

Kod źródłowy wersji Open Source udostępniany jest na licencji **GNU Affero General Public License v3.0 (AGPL-3.0)**. Szczegóły w pliku [LICENSE](LICENSE).
