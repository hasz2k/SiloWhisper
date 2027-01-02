<div align="center">

# SiloWhisper

**Local AI Transcription & Meeting Notes — 100% offline, private, on Windows, macOS and Linux**

*(formerly AI-transkrypt)*

**[silowhisper.com](https://silowhisper.com)** · [Download](https://silowhisper.com/#install) · [Microsoft Store](https://apps.microsoft.com/detail/9NW2HPJ9DC8S) · [Pricing](https://silowhisper.com/pricing/) · [Strona po polsku](https://silowhisper.com/pl/)

[![Version](https://img.shields.io/badge/version-0.6.0-orange.svg)](https://github.com/hasz2k/SiloWhisper/releases)
[![License: AGPL v3](https://img.shields.io/badge/License-AGPL_v3-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS%20(Apple%20Silicon)%20%7C%20Windows%20(x64)-lightgrey.svg)](#-installation)

[English](#-english) · [Polski](#-polski) · [Deutsch](#-deutsch)

**🆕 0.6.0:** [Click a word to hear it · keep asking · more formats](#whats-new-in-060) · [Nowości](#nowości-w-060) · [Neuigkeiten](#neu-in-060)

![SiloWhisper: live captions with translation](docs/img/live-captions.webp)

</div>

---

## 🇬🇧 English

### Table of contents

- [What's new in 0.6.0](#whats-new-in-060)
- [Why SiloWhisper?](#why-silowhisper)
- [Free version and Pro](#free-version-and-pro)
- [Features](#-features)
- [How does it compare?](#how-does-it-compare)
- [FAQ](#faq)
- [Installation](#-installation)
- [Usage](#-usage)
- [Building from source](#%EF%B8%8F-building-from-source)
- [Tech stack](#-tech-stack)
- [Roadmap](#%EF%B8%8F-roadmap)
- [Reporting bugs](#-reporting-bugs)
- [License](#-license)

### What's new in 0.6.0

| 🔊 Click a word to hear it | 💬 Keep asking | 🎞️ More formats |
|---|---|---|
| Open a transcript in the “With time” view and click a word. The recording plays from that place, so you can check a name or a number right away. | After your own question you can ask follow-up questions about the same recording. The whole conversation counts as one free use. | Voice messages in Opus, iPhone videos in MOV and browser recordings in WEBM now open too. The app accepts 19 file extensions. |

**Also in this version**

- **An interrupted recording is not lost.** If the app or the computer stops during a recording, the app keeps the file and tells you about it at the next start.
- **A folder for your recordings.** Recordings made in the app stay on your computer until you delete them. Settings show how much space they take.
- **Transcription from a file address.** Paste a direct link to an audio or video file, for example a podcast MP3. Pages such as YouTube do not work.
- **History order:** newest, recently used or by name.
- **Faster answers with Ollama.** In our test on a Mac with an M1 chip, an answer that took about a minute now takes 25 seconds.
- **One running copy.** Starting the app again brings the open window to the front, so a second copy cannot disturb a recording.

### Why SiloWhisper?

SiloWhisper is an open-source desktop app for **offline transcription** and **meeting notes**. It turns recordings, video files, system audio and your microphone into text with **Whisper**, and a **local LLM** writes summaries and action items. There is no cloud, no account and no upload. It is a private, offline alternative to Otter.ai, MacWhisper and Granola.

Most transcription tools send your recordings to someone else's server. SiloWhisper runs **whisper.cpp** (via `whisper-rs`) directly on your machine, so interviews, meetings and lectures stay on your computer. It uses **Vulkan** (with a CPU fallback) on Linux and Windows and **Metal** on macOS for hardware acceleration. You do not need CUDA, Python, PyTorch, a subscription or API keys. An optional offline **AI assistant** turns transcripts into summaries, action items or a cleaned-up text, also without leaving your computer.

**Guides:** [offline transcription](https://silowhisper.com/offline-transcription/) · [interviews](https://silowhisper.com/interview-transcription/) · [SRT subtitles](https://silowhisper.com/srt-subtitles/) · [lectures](https://silowhisper.com/lecture-transcription/) · [Parakeet](https://silowhisper.com/parakeet-transcription/) · [Otter.ai alternative](https://silowhisper.com/otter-alternative/) · [MacWhisper for Windows](https://silowhisper.com/macwhisper-for-windows/)

### Free version and Pro

| | Free | Pro |
|---|---|---|
| Transcription, recording, live captions | no limit | no limit |
| Queue, history, vocabulary, export | no limit | no limit |
| Speaker recognition | 3 full uses, then the first 3 minutes of each recording | no limit |
| AI assistant | 3 full uses, then the beginning of the text (about 3 minutes of speech) | no limit |

Recordings under 3 minutes, short texts, errors and cancelled tasks do not use up the trial. Pro is a one-time payment for all your computers. The key arrives by email and the app checks it offline. Current price: **[silowhisper.com/pricing](https://silowhisper.com/pricing/)**.

### ✨ Features

| | |
|---|---|
| 🔒 **100% local** | Audio files and transcripts never leave your machine. |
| ⚡ **Native GPU acceleration** | Fast inference via **Vulkan** on Linux (AMD/Intel, with CPU fallback; NVIDIA has been tested only on a GeForce GT 1030), **Metal** on macOS (Apple Silicon) and **Vulkan** on Windows. |
| 🎧 **System audio & microphone capture** | Record desktop audio (online meetings, browser, lectures) with one click. **Linux:** system audio, microphone or both via PipeWire `pw-record` / `pactl`. **macOS:** native `ScreenCaptureKit` for system audio (macOS 13.0+, no virtual audio drivers needed) and CoreAudio for the microphone. **Windows:** WASAPI (system audio from any output device, or a microphone). |
| 🧠 **Built-in model manager** | Download, switch and delete Whisper GGML models (`tiny`, `base`, `small`, `medium`, `large-v3-turbo`) and AI models right inside the app. On first launch, a setup screen shows how much memory your computer has and which models fit. |
| 🍎 **Built-in macOS engine (optional)** | On **macOS 26 or newer** you can choose Apple's built-in speech recognition instead of Whisper, on first launch or later in Settings. No model download and much faster. **English and German only (no Polish)**, and **the vocabulary does not work** with it, so names and terms may come out wrong. Whisper stays the default and transcribes every other language. |
| 🦜 **Parakeet engine (optional)** | An alternative to Whisper for computers without a strong graphics card. **NVIDIA Parakeet TDT 0.6B v3** runs on the processor and knows 25 European languages. In our tests it made fewer mistakes than Whisper Small and ran faster on the processor. One 640 MB download, chosen in Settings. The vocabulary does not work with it, and live captions stay with Whisper. |
| 🤖 **Offline AI assistant** | **Summary**, **Decisions & action items** and **Text cleanup** for any transcript, streamed live. Runs on a bundled **llama.cpp** (`llama-server`) with GGUF models (**Qwen 2.5** 3B / 7B, Polish **Bielik** 4.5B / 11B), or on your local **Ollama** if it is running. Export the result to **Markdown/TXT** or **PDF**. |
| 💬 **Live captions (test)** | Captions from the microphone or the computer's sound, with optional translation into Polish, English or German by a local AI model. |
| 🎞️ **Wide format support** | `.mp3` `.wav` `.m4a` `.ogg` `.opus` `.flac` `.aac` `.mp4` `.mov` `.mkv` `.webm` `.m4v` `.3gp` `.m4b` `.oga` `.mka` `.aiff` `.aif` `.caf`. AVI, WMA, AMR, TS and 5.1 sound do not work. |
| ⏱️ **Timestamps & multi-format export** | Timestamped transcript view and export to **TXT**, **SRT**, **VTT**, **DOCX** or **PDF** (full Unicode / Polish diacritics support). |
| 🗣️ **Speaker recognition** | Labels who is speaking, fully offline. Two small models are downloaded the first time you turn it on. When you record microphone and system audio together, your voice and the other side are labeled separately. |
| 📚 **History, queue & vocabulary** | Searchable transcript history stored on your computer, a queue for many files or a whole folder, and a vocabulary for names and terms. |
| 🔄 **Automatic updates** | The app tells you about a new version and installs it after you click. Does not apply to the `.tar.gz` package. |
| 🌍 **Three languages** | Interface in Polish, English or German, detected automatically from your OS. Recognition language: 17 to choose from, or Auto. |
| 🛑 **Task cancellation** | Stop a running transcription at any time. |
| 🧪 **Opt-in diagnostics** | Copy an environment report (no recording content) to the clipboard and open a GitHub issue in one click. |

### How does it compare?

| | SiloWhisper | Otter.ai | MacWhisper | Granola |
|---|---|---|---|---|
| Transcription on your own computer | ✅ always | ❌ (cloud) | ✅ (cloud optional) | ❌ (cloud) |
| AI summaries with a local model | ✅ built in, or Ollama | – | ✅ with Ollama or LM Studio | ❌ (cloud) |
| Desktop app | Windows, macOS, Linux | Windows, macOS | macOS | Windows, macOS |
| Open source | ✅ AGPL-3.0 | – | – | – |

<sub>Based on each product's public pages, checked on 14 December 2026. “–” means we found no information there. Something out of date? Please open an issue.</sub>

### FAQ

**Does SiloWhisper send my audio to the cloud?**
No. Transcription (whisper.cpp) and the AI assistant (llama.cpp or your local Ollama) run on your computer. The internet is used only to download the app, the models you choose and a file from an address you enter, and at startup to check GitHub for a new version (no recordings or transcripts are sent).

**Which languages does it support?**
The interface is in English, Polish and German. For the recording you choose one of 17 languages or Auto: Polish, English, German, Spanish, French, Italian, Portuguese, Dutch, Czech, Slovak, Ukrainian, Romanian, Hungarian, Swedish, Danish, Norwegian and Turkish.

**Does it work on Windows 11, Apple Silicon and Linux?**
Linux (x86_64) and macOS 13+ on Apple Silicon are supported. Windows 10 and 11 (x64) are supported.

**Is it free?**
Transcription, recording, live captions and export are free, without a limit. Speaker recognition and the AI assistant can be tried for free; using them without a limit requires [Pro](#free-version-and-pro), a one-time payment. The code is open under AGPL-3.0.

### 📦 Installation

> Available for **Linux**, **macOS (Apple Silicon)** and, from **v0.4.0**, **Windows (x64)**.

Download the latest release (**v0.6.0**) from **[Releases](https://github.com/hasz2k/SiloWhisper/releases)**.

#### 🐧 Linux

Tested on CachyOS / Arch, Debian and Fedora.

**Runtime requirements:**
- **glibc 2.39 or newer**: Ubuntu 24.04, Debian 13, Fedora 40 or newer, and up-to-date Arch-based systems
- **A processor with AVX2** (most PCs since about 2013)
- **PipeWire** with `pw-record` (package `pipewire` on Arch, `pipewire-utils` or equivalent elsewhere), required for audio capture
- **`pactl`** (package `libpulse` on Arch, `pulseaudio-utils` on Debian/Ubuntu/Fedora), used to list and select audio sources
- **`webkit2gtk-4.1`**
- **Vulkan drivers**, e.g. `vulkan-radeon` / `vulkan-intel` (Arch) or `mesa-vulkan-drivers` (Debian/Fedora) for AMD/Intel. Without them the app falls back to CPU

> ⚠️ **NVIDIA: tested only on a GeForce GT 1030**, where transcription works. If you have another NVIDIA card, please share your results (working or not). A 15-minute test is described in **[TESTING.md](TESTING.md#english)**.

**Tarball (x86_64, any distro):**

```bash
tar -xzf silowhisper-0.6.0-linux-x86_64.tar.gz
./silowhisper
```

**AppImage:**

```bash
chmod +x SiloWhisper_0.6.0_amd64.AppImage
./SiloWhisper_0.6.0_amd64.AppImage
```

**Debian / Ubuntu:**

```bash
sudo apt install ./SiloWhisper_0.6.0_amd64.deb
```

**Fedora:**

```bash
sudo dnf install ./SiloWhisper-0.6.0-1.x86_64.rpm
```

#### 🍎 macOS (Apple Silicon)

**Requirements:**
- **macOS 13.0 (Ventura)** or later on **Apple Silicon (`arm64` — M1 / M2 / M3 / M4)**. The built-in AI assistant needs macOS 13.3 or later.

Download `SiloWhisper_0.6.0_aarch64.dmg` from **[Releases](https://github.com/hasz2k/SiloWhisper/releases)**, drag **SiloWhisper.app** to `/Applications`, and run:

```bash
xattr -cr /Applications/SiloWhisper.app
```

> ℹ️ Because the release binary is ad-hoc signed, removing the Gatekeeper quarantine attribute (`xattr -cr`) is required before the first launch. To capture system audio, grant **Screen & System Audio Recording** permission in *System Settings → Privacy & Security*.

> ⚠️ **Upgrading from ai-transkrypt (v0.4.0 or older):** quit the app and delete `/Applications/ai-transkrypt.app` before you install SiloWhisper. Your models and settings stay, because they are stored outside the app. If both apps are in `/Applications`, macOS can open the old one instead of SiloWhisper, for example from the Dock or after granting a permission. You may need to grant the **Screen & System Audio Recording** permission again.

#### 🪟 Windows (x64)

Tested on Windows 10 and Windows 11 (x64) with an AMD Radeon RX 5500 XT.

**What the package needs:**
- **Windows 10 or Windows 11, 64-bit (x64).** Windows on ARM is not supported.
- **A graphics card with a Vulkan driver. This is required.** The app loads `vulkan-1.dll`, which comes with the normal graphics driver from AMD, NVIDIA or Intel. Without it the app does not start. If the app does not open, update your graphics driver first. The only NVIDIA card tested so far is a GeForce GT 1030.
- **Microsoft Edge WebView2 Runtime.** Windows 11 and an up-to-date Windows 10 already have it. If it is missing, the installer downloads it, so the first installation needs an internet connection.
- **About 170 MB of disk space** for the app, plus the Whisper models you download (for example `small` is 465 MB).

**What the package does not need:**
- **No administrator rights.** The app installs for the current user into `%LOCALAPPDATA%\SiloWhisper`.
- **No Visual C++ Redistributable.** The required Microsoft runtime files (`msvcp140.dll`, `vcruntime140.dll`, `vcruntime140_1.dll`) are installed next to the app.
- **No CUDA, Python or extra audio drivers.**

**Microsoft Store (easiest):** install **[Silowhisper](https://apps.microsoft.com/detail/9NW2HPJ9DC8S)** or run `winget install 9NW2HPJ9DC8S -s msstore`. Microsoft signs this version, so there is no SmartScreen warning, and the Store installs the updates.

**Installer from GitHub:**

1. Download `SiloWhisper_0.6.0_x64-setup.exe` from **[Releases](https://github.com/hasz2k/SiloWhisper/releases)**.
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
2. Choose the recording language, or **Auto**.
3. Either **open a file** (audio or video) or **record audio** with one click. Pick the source first: **system audio**, **microphone** or both at once.
4. Start the transcription. You can cancel it at any time.
   For captions during a meeting or a video, open **Live captions**, choose the sound source and, if you want, the translation language.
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

SiloWhisper follows an **Open Core** model: the core desktop app stays free and open source under AGPL-3.0, and Pro removes the limits on speaker recognition and the AI assistant.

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
- [x] **Phase 6 — v0.5.0: German & macOS engine**
  - [x] German user interface and recognition language
  - [x] Optional built-in Apple speech engine on macOS 26+ (English and German)
  - [x] Support for SiloWhisper Pro license keys
- [x] **Phase 7 — v0.5.1: Live captions & Pro**
  - [x] Live captions from the microphone and system audio (test feature)
  - [x] Caption translation with a local AI model
  - [x] New interface with four screens
  - [x] Graphics card selection
  - [x] SiloWhisper Pro
- [x] **Phase 8 — v0.5.2: Parakeet & meeting statistics**
  - [x] Parakeet v3 speech engine for the processor
  - [x] 17 recording languages
  - [x] Meeting statistics in the window, PDF and DOCX
  - [x] Labels on AI-generated text
- [x] **Phase 9 — v0.5.3: Transcript editor & notes**
  - [x] Correct the transcript in the app, with corrections saved in History
  - [x] One formatted note per recording, export to PDF, DOCX and TXT
  - [x] Your own question to the AI assistant about a recording
- [x] **Phase 10 — v0.6.0: Playback & conversation**
  - [x] Playback from a clicked word
  - [x] Follow-up questions about a recording
  - [x] Opus, WEBM, MOV and more formats
  - [x] Rescue of interrupted recordings and a recordings folder

### 🐛 Reporting bugs

Please open an issue on **[GitHub Issues](https://github.com/hasz2k/SiloWhisper/issues)**. Use the built-in **diagnostics** button to copy your environment report (OS, kernel, desktop session, GPU, audio server, model status) and paste it into the issue. The report never includes your recordings or transcripts.

### 📄 License

The open-source edition is licensed under the **GNU Affero General Public License v3.0 (AGPL-3.0)**. See [LICENSE](LICENSE) for details.

The optional Parakeet speech model is [parakeet-tdt-0.6b-v3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3) by NVIDIA, licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), converted to int8 ONNX by the sherpa-onnx project. NVIDIA does not endorse SiloWhisper.

---

## 🇵🇱 Polski

*(wcześniej AI-transkrypt)*

### Spis treści

- [Nowości w 0.6.0](#nowości-w-060)
- [Dlaczego SiloWhisper?](#dlaczego-silowhisper)
- [Wersja darmowa i Pro](#wersja-darmowa-i-pro)
- [Funkcje](#-funkcje)
- [Instalacja](#-instalacja)
- [Jak używać](#%EF%B8%8F-jak-używać)
- [Budowanie ze źródeł](#%EF%B8%8F-budowanie-ze-źródeł)
- [Technologie](#-technologie)
- [Plan rozwoju](#%EF%B8%8F-plan-rozwoju)
- [Zgłaszanie błędów](#-zgłaszanie-błędów)
- [Licencja](#-licencja)

### Nowości w 0.6.0

| 🔊 Kliknij słowo i posłuchaj | 💬 Dopytuj dalej | 🎞️ Więcej formatów |
|---|---|---|
| Otwórz transkrypcję w widoku „Z czasem” i kliknij słowo. Nagranie zagra od tego miejsca, więc od razu sprawdzisz nazwisko albo liczbę. | Po własnym pytaniu możesz dopytywać o to samo nagranie. Cała rozmowa liczy się jako jedno darmowe użycie. | Program otwiera też głosówki Opus, filmy MOV z iPhone'a i nagrania WEBM z przeglądarki. Przyjmuje 19 rozszerzeń plików. |

**Także w tej wersji**

- **Przerwane nagranie nie przepada.** Gdy program albo komputer wyłączy się w trakcie nagrywania, program zachowa plik i powie o tym przy następnym uruchomieniu.
- **Folder na nagrania.** Nagrania zrobione w programie zostają na komputerze, dopóki ich nie usuniesz. W Ustawieniach widać, ile zajmują miejsca.
- **Transkrypcja z adresu pliku.** Wklej bezpośredni adres pliku audio lub wideo, na przykład MP3 z podcastem. Strony takie jak YouTube nie działają.
- **Kolejność w Historii:** najnowsze, ostatnio używane albo według nazwy.
- **Szybsze odpowiedzi z Ollamą.** W naszym teście na Macu z układem M1 odpowiedź, która zajmowała około minuty, zajmuje teraz 25 sekund.
- **Jedna uruchomiona kopia.** Ponowne uruchomienie pokazuje otwarte okno, więc druga kopia nie zakłóci nagrywania.

### Dlaczego SiloWhisper?

Większość narzędzi do transkrypcji wysyła nagrania na cudzy serwer. SiloWhisper uruchamia **whisper.cpp** (przez `whisper-rs`) bezpośrednio na Twoim komputerze, więc wywiady, spotkania i wykłady nigdzie nie wychodzą. Akceleracja sprzętowa działa natywnie przez **Vulkan** (z awaryjnym trybem CPU) na Linuxie i Windows oraz **Metal** na macOS, więc nie potrzebujesz CUDA, Pythona, PyTorcha, subskrypcji ani kluczy API. Opcjonalny **asystent AI** działa offline i robi z transkrypcji streszczenie, listę zadań albo zredagowany tekst, też bez wysyłania czegokolwiek z komputera.

**Poradniki:** [transkrypcja offline](https://silowhisper.com/pl/transkrypcja-offline/) · [wywiady](https://silowhisper.com/pl/transkrypcja-wywiadu/) · [napisy SRT](https://silowhisper.com/pl/napisy-srt/) · [wykłady](https://silowhisper.com/pl/transkrypcja-wykladow/) · [Parakeet po polsku](https://silowhisper.com/pl/parakeet-po-polsku/) · [alternatywa dla Otter.ai](https://silowhisper.com/pl/alternatywa-otter/) · [MacWhisper na Windows](https://silowhisper.com/pl/macwhisper-na-windows/)

### Wersja darmowa i Pro

| | Darmowa | Pro |
|---|---|---|
| Transkrypcja, nagrywanie, napisy na żywo | bez limitu | bez limitu |
| Kolejka, historia, słownik, eksport | bez limitu | bez limitu |
| Rozpoznawanie mówców | 3 pełne użycia, potem pierwsze 3 minuty każdego nagrania | bez limitu |
| Asystent AI | 3 pełne użycia, potem początek tekstu (około 3 minut mowy) | bez limitu |

Nagrania krótsze niż 3 minuty, krótkie teksty, błędy i przerwane zadania nie zużywają prób. Za Pro płacisz raz, a licencja obejmuje wszystkie Twoje komputery. Klucz przychodzi mailem, a program sprawdza go bez internetu. Aktualna cena: **[silowhisper.com/pl/pricing](https://silowhisper.com/pl/pricing/)**.

### ✨ Funkcje

| | |
|---|---|
| 🔒 **100% lokalnie** | Nagrania i wygenerowany tekst nigdy nie opuszczają Twojego komputera. |
| ⚡ **Natywna akceleracja GPU** | Szybka transkrypcja przez **Vulkan** na Linuxie (AMD i Intel, z awaryjnym trybem CPU; z kart NVIDIA sprawdziliśmy tylko GeForce GT 1030), **Metal** na macOS (Apple Silicon) oraz **Vulkan** na Windows. |
| 🎧 **Nagrywanie dźwięku systemowego i mikrofonu** | Nagrywanie prosto z wyjścia audio (spotkania online, przeglądarka, wykłady) jednym kliknięciem. **Linux:** dźwięk systemowy, mikrofon albo oba naraz przez PipeWire `pw-record` / `pactl`. **macOS:** natywne `ScreenCaptureKit` dla dźwięku systemowego (macOS 13.0+, bez wirtualnych sterowników audio) i CoreAudio dla mikrofonu. **Windows:** WASAPI (dźwięk systemowy z dowolnego wyjścia albo mikrofon). |
| 🧠 **Wbudowany menedżer modeli** | Pobieranie, przełączanie i usuwanie modeli Whisper GGML (`tiny`, `base`, `small`, `medium`, `large-v3-turbo`) i modeli AI bezpośrednio w aplikacji. Przy pierwszym uruchomieniu ekran wyboru pokazuje, ile pamięci ma komputer i które modele się zmieszczą. |
| 🍎 **Wbudowany silnik macOS (opcja)** | Na **macOS 26 i nowszym** możesz wybrać wbudowane rozpoznawanie mowy Apple zamiast Whispera, przy pierwszym uruchomieniu albo później w Ustawieniach. Bez pobierania modelu i dużo szybciej. **Tylko angielski i niemiecki (bez polskiego)**, a **słownik z nim nie działa**, więc nazwiska i terminy mogą wyjść z błędami. Whisper zostaje domyślny i przepisuje wszystkie pozostałe języki. |
| 🦜 **Silnik Parakeet (opcja)** | Zamiast Whispera, dla komputerów bez mocnej karty graficznej. **NVIDIA Parakeet TDT 0.6B v3** działa na procesorze i zna 25 języków europejskich. W naszych testach mylił się mniej niż Whisper Small i działał szybciej na procesorze. Jedno pobranie (640 MB), wybór w Ustawieniach. Słownik z nim nie działa, a napisy na żywo nadal robi Whisper. |
| 🤖 **Asystent AI offline** | **Streszczenie**, **Decyzje i zadania** oraz **Redakcja tekstu** dla każdej transkrypcji, z odpowiedzią na żywo. Działa na wbudowanym **llama.cpp** (`llama-server`) z modelami GGUF (**Qwen 2.5** 3B / 7B, polski **Bielik** 4.5B / 11B) albo na Twojej lokalnej **Ollamie**, jeśli jest uruchomiona. Wynik eksportujesz do **Markdown/TXT** lub **PDF**. |
| 💬 **Napisy na żywo (test)** | Napisy z mikrofonu albo z dźwięku komputera, z opcjonalnym tłumaczeniem na polski, angielski lub niemiecki przez lokalny model AI. |
| 🎞️ **Wiele formatów** | `.mp3` `.wav` `.m4a` `.ogg` `.opus` `.flac` `.aac` `.mp4` `.mov` `.mkv` `.webm` `.m4v` `.3gp` `.m4b` `.oga` `.mka` `.aiff` `.aif` `.caf`. AVI, WMA, AMR, TS i dźwięk 5.1 nie działają. |
| ⏱️ **Znaczniki czasu i eksport wieloformatowy** | Podgląd transkrypcji ze znacznikami czasu i eksport do **TXT**, **SRT**, **VTT**, **DOCX** lub **PDF** (z pełną obsługą polskich znaków). |
| 🗣️ **Rozpoznawanie mówców** | Podpisuje, kto mówi, w pełni offline. Dwa małe modele pobierają się przy pierwszym włączeniu. Gdy nagrywasz mikrofon i dźwięk systemowy naraz, Twój głos i druga strona są podpisane osobno. |
| 📚 **Historia, kolejka i słownik** | Historia transkrypcji z wyszukiwaniem, zapisana na Twoim komputerze, kolejka wielu plików lub całego folderu oraz słownik nazw i terminów. |
| 🔄 **Automatyczne aktualizacje** | Aplikacja informuje o nowej wersji i instaluje ją po kliknięciu. Nie dotyczy paczki `.tar.gz`. |
| 🌍 **Trzy języki** | Interfejs po polsku, angielsku albo niemiecku, wykrywany automatycznie na podstawie ustawień systemu. Język rozpoznawania: 17 do wyboru albo automatyczny. |
| 🛑 **Anulowanie zadań** | Trwającą transkrypcję możesz przerwać w dowolnym momencie. |
| 🧪 **Diagnostyka (opt-in)** | Kopiowanie raportu środowiska (bez treści nagrań) do schowka i zgłaszanie błędu na GitHubie jednym kliknięciem. |

### 📦 Instalacja

> Dostępne dla systemów **Linux**, **macOS (Apple Silicon)** oraz, od wersji **v0.4.0**, **Windows (x64)**.

Pobierz najnowsze wydanie (**v0.6.0**) z zakładki **[Releases](https://github.com/hasz2k/SiloWhisper/releases)**.

#### 🐧 Linux

Testowane na CachyOS / Arch, Debianie i Fedorze.

**Wymagania systemowe:**
- **glibc 2.39 lub nowszy**: Ubuntu 24.04, Debian 13, Fedora 40 lub nowsze oraz aktualne systemy oparte na Archu
- **Procesor z AVX2** (większość komputerów od około 2013 roku)
- **PipeWire** z narzędziem `pw-record` (pakiet `pipewire` na Archu, `pipewire-utils` lub odpowiednik w innych dystrybucjach), potrzebne do nagrywania dźwięku
- **`pactl`** (pakiet `libpulse` na Archu, `pulseaudio-utils` na Debianie/Ubuntu/Fedorze), służy do wykrywania i wyboru źródeł dźwięku
- **`webkit2gtk-4.1`**
- **Sterowniki Vulkan**, np. `vulkan-radeon` / `vulkan-intel` (Arch) lub `mesa-vulkan-drivers` (Debian/Fedora) dla AMD/Intel. Bez nich aplikacja przełącza się na CPU

> ⚠️ **NVIDIA: sprawdziliśmy tylko GeForce GT 1030** i transkrypcja na niej działa. Jeśli masz inną kartę NVIDIA, podziel się wynikiem (działa czy nie). 15-minutowy test opisuje **[TESTING.md](TESTING.md#polski)**.

**Archiwum (x86_64, dowolna dystrybucja):**

```bash
tar -xzf silowhisper-0.6.0-linux-x86_64.tar.gz
./silowhisper
```

**AppImage:**

```bash
chmod +x SiloWhisper_0.6.0_amd64.AppImage
./SiloWhisper_0.6.0_amd64.AppImage
```

**Debian / Ubuntu:**

```bash
sudo apt install ./SiloWhisper_0.6.0_amd64.deb
```

**Fedora:**

```bash
sudo dnf install ./SiloWhisper-0.6.0-1.x86_64.rpm
```

#### 🍎 macOS (Apple Silicon)

**Wymagania:**
- **macOS 13.0 (Ventura)** lub nowszy na **Apple Silicon (`arm64` — M1 / M2 / M3 / M4)**. Wbudowany asystent AI wymaga macOS 13.3 lub nowszego.

Pobierz plik `SiloWhisper_0.6.0_aarch64.dmg` z zakładki **[Releases](https://github.com/hasz2k/SiloWhisper/releases)**, przeciągnij **SiloWhisper.app** do `/Applications`, a następnie usuń flagę kwarantanny Gatekeepera w Terminalu:

```bash
xattr -cr /Applications/SiloWhisper.app
```

> ℹ️ Ponieważ paczka nie jest podpisana płatnym certyfikatem Apple Developer ID, przed pierwszym uruchomieniem należy zdjąć atrybut kwarantanny (`xattr -cr`). Aby nagrywać dźwięk systemowy, zezwól na dostęp w *Ustawienia systemowe → Prywatność i ochrona → Nagrywanie ekranu i dźwięku systemowego*.

> ⚠️ **Aktualizacja z ai-transkrypt (v0.4.0 lub starszej):** zamknij aplikację i usuń `/Applications/ai-transkrypt.app` przed instalacją SiloWhisper. Modele i ustawienia zostaną, bo są zapisane poza aplikacją. Jeśli w `/Applications` są obie aplikacje, macOS może otworzyć starą zamiast SiloWhisper, np. z Docka albo po nadaniu uprawnienia. Uprawnienie **Nagrywanie ekranu i dźwięku systemowego** może trzeba nadać od nowa.

#### 🪟 Windows (x64)

Testowane na Windows 10 i Windows 11 (x64) z kartą AMD Radeon RX 5500 XT.

**Czego wymaga paczka:**
- **Windows 10 lub Windows 11, 64-bitowy (x64).** Windows na procesorach ARM nie jest obsługiwany.
- **Karta graficzna ze sterownikiem Vulkan. To wymóg obowiązkowy.** Aplikacja wczytuje plik `vulkan-1.dll`, który instaluje się razem ze zwykłym sterownikiem karty od AMD, NVIDII lub Intela. Bez niego aplikacja się nie uruchomi. Jeśli aplikacja się nie otwiera, najpierw zaktualizuj sterownik karty graficznej. Z kart NVIDIA sprawdziliśmy dotąd tylko GeForce GT 1030.
- **Microsoft Edge WebView2 Runtime.** Windows 11 i zaktualizowany Windows 10 mają go już w systemie. Jeśli go brakuje, instalator sam go pobierze, więc przy pierwszej instalacji potrzebny jest internet.
- **Około 170 MB miejsca na dysku** na aplikację oraz miejsce na pobrane modele Whisper (np. `small` zajmuje 465 MB).

**Czego paczka nie wymaga:**
- **Uprawnień administratora.** Aplikacja instaluje się dla bieżącego użytkownika w `%LOCALAPPDATA%\SiloWhisper`.
- **Pakietu Visual C++ Redistributable.** Potrzebne pliki Microsoftu (`msvcp140.dll`, `vcruntime140.dll`, `vcruntime140_1.dll`) instalują się razem z aplikacją.
- **CUDA, Pythona ani dodatkowych sterowników audio.**

**Microsoft Store (najprościej):** zainstaluj **[Silowhisper](https://apps.microsoft.com/detail/9NW2HPJ9DC8S)** albo wpisz `winget install 9NW2HPJ9DC8S -s msstore`. Tę wersję podpisuje Microsoft, więc nie ma ostrzeżenia SmartScreen, a aktualizacje instaluje Sklep.

**Instalator z GitHuba:**

1. Pobierz plik `SiloWhisper_0.6.0_x64-setup.exe` z zakładki **[Releases](https://github.com/hasz2k/SiloWhisper/releases)**.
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
2. Wybierz język nagrania albo wykrywanie automatyczne.
3. **Otwórz plik** (audio lub wideo) albo **nagraj dźwięk** jednym kliknięciem. Najpierw wybierz źródło: **dźwięk systemowy**, **mikrofon** albo oba naraz.
4. Uruchom transkrypcję. W każdej chwili możesz ją anulować.
   Jeśli chcesz mieć napisy w trakcie spotkania albo filmu, otwórz **Napisy na żywo**, wybierz źródło dźwięku i ewentualnie język tłumaczenia.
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

Projekt rozwijany jest w modelu **Open Core**: podstawowa wersja desktopowa pozostaje darmowa i otwarta na licencji AGPL-3.0, a Pro zdejmuje limity z rozpoznawania mówców i asystenta AI.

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
- [x] **Faza 6 — v0.5.0: niemiecki i silnik macOS**
  - [x] Interfejs i język rozpoznawania po niemiecku
  - [x] Opcjonalny wbudowany silnik mowy Apple na macOS 26+ (angielski i niemiecki)
  - [x] Obsługa kluczy licencji SiloWhisper Pro
- [x] **Faza 7 — v0.5.1: napisy na żywo i Pro**
  - [x] Napisy na żywo z mikrofonu i dźwięku systemowego (funkcja testowa)
  - [x] Tłumaczenie napisów lokalnym modelem AI
  - [x] Nowy interfejs z czterema ekranami
  - [x] Wybór karty graficznej
  - [x] SiloWhisper Pro
- [x] **Faza 8 — v0.5.2: Parakeet i statystyki spotkania**
  - [x] Silnik mowy Parakeet v3 na procesor
  - [x] 17 języków nagrania
  - [x] Statystyki spotkania w oknie, PDF i DOCX
  - [x] Oznaczenia tekstu z AI
- [x] **Faza 9 — v0.5.3: Edytor transkrypcji i notatki**
  - [x] Poprawianie transkrypcji w programie, z zapisem w Historii
  - [x] Notatka z formatowaniem do każdego nagrania, eksport do PDF, DOCX i TXT
  - [x] Własne pytanie do asystenta AI o nagranie
- [x] **Faza 10 — v0.6.0: Odsłuch i rozmowa**
  - [x] Odsłuch od klikniętego słowa
  - [x] Dopytywanie o nagranie
  - [x] Opus, WEBM, MOV i więcej formatów
  - [x] Ratowanie przerwanych nagrań i folder na nagrania

### 🐛 Zgłaszanie błędów

Zgłoś problem w **[GitHub Issues](https://github.com/hasz2k/SiloWhisper/issues)**. Użyj wbudowanego przycisku **diagnostyki**, żeby skopiować raport środowiska (system, jądro, sesja graficzna, GPU, serwer audio, stan modelu), i wklej go do zgłoszenia. Raport nigdy nie zawiera nagrań ani transkrypcji.

### 📄 Licencja

Kod źródłowy wersji Open Source udostępniany jest na licencji **GNU Affero General Public License v3.0 (AGPL-3.0)**. Szczegóły w pliku [LICENSE](LICENSE).

Opcjonalny model mowy Parakeet to [parakeet-tdt-0.6b-v3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3) firmy NVIDIA na licencji [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), przerobiony na format ONNX int8 przez projekt sherpa-onnx. NVIDIA nie firmuje SiloWhispera.

---

## 🇩🇪 Deutsch

*(früher AI-transkrypt)*

### Inhaltsverzeichnis

- [Neu in 0.6.0](#neu-in-060)
- [Warum SiloWhisper?](#warum-silowhisper)
- [Kostenlose Version und Pro](#kostenlose-version-und-pro)
- [Funktionen](#-funktionen)
- [Vergleich](#vergleich)
- [Häufige Fragen](#häufige-fragen)
- [Installation](#-installation-1)
- [Verwendung](#%EF%B8%8F-verwendung)
- [Aus dem Quellcode bauen](#%EF%B8%8F-aus-dem-quellcode-bauen)
- [Technik](#-technik)
- [Entwicklungsplan](#%EF%B8%8F-entwicklungsplan)
- [Fehler melden](#-fehler-melden)
- [Lizenz](#-lizenz)

### Neu in 0.6.0

| 🔊 Wort anklicken und anhören | 💬 Weiter nachfragen | 🎞️ Mehr Formate |
|---|---|---|
| Öffne ein Transkript in der Ansicht „Mit Zeit“ und klicke auf ein Wort. Die Aufnahme spielt ab dieser Stelle, so prüfst du einen Namen oder eine Zahl sofort. | Nach deiner eigenen Frage kannst du zur selben Aufnahme weiter nachfragen. Das ganze Gespräch zählt als eine kostenlose Nutzung. | Auch Sprachnachrichten in Opus, iPhone-Videos in MOV und Browser-Aufnahmen in WEBM lassen sich öffnen. Die App nimmt 19 Dateiendungen an. |

**Außerdem in dieser Version**

- **Eine unterbrochene Aufnahme geht nicht verloren.** Wenn die App oder der Computer während der Aufnahme ausfällt, behält die App die Datei und meldet es beim nächsten Start.
- **Ein Ordner für deine Aufnahmen.** Aufnahmen aus der App bleiben auf deinem Computer, bis du sie löschst. In den Einstellungen siehst du, wie viel Platz sie brauchen.
- **Transkription von einer Dateiadresse.** Füge die direkte Adresse einer Audio- oder Videodatei ein, zum Beispiel einer Podcast-MP3. Seiten wie YouTube funktionieren nicht.
- **Reihenfolge im Verlauf:** neueste, zuletzt verwendet oder nach Name.
- **Schnellere Antworten mit Ollama.** In unserem Test auf einem Mac mit M1-Chip dauert eine Antwort, die etwa eine Minute brauchte, jetzt 25 Sekunden.
- **Nur eine laufende Kopie.** Ein erneuter Start holt das offene Fenster nach vorn, so kann eine zweite Kopie keine Aufnahme stören.

### Warum SiloWhisper?

SiloWhisper ist eine Open-Source-Desktop-App für **Offline-Transkription** und **Besprechungsnotizen**. Sie wandelt Aufnahmen, Videodateien, Systemton und Mikrofon mit **Whisper** in Text um, und ein **lokales Sprachmodell** schreibt Zusammenfassungen und Aufgabenlisten: **ohne Cloud**, ohne Konto, ohne Upload. Eine private Offline-Alternative zu Otter.ai, MacWhisper und Granola.

Die meisten Transkriptionsprogramme schicken deine Aufnahmen auf fremde Server. SiloWhisper führt **whisper.cpp** (über `whisper-rs`) direkt auf deinem Rechner aus, sodass Interviews, Besprechungen und Vorlesungen auf deinem Computer bleiben. Die Hardwarebeschleunigung läuft nativ über **Vulkan** (mit CPU als Ausweichlösung) unter Linux und Windows und über **Metal** unter macOS. CUDA, Python, PyTorch, Abos oder API-Schlüssel sind nicht nötig. Ein optionaler **KI-Assistent** macht aus Transkripten Zusammenfassungen, Aufgabenlisten oder einen bereinigten Text, ebenfalls ohne dass etwas deinen Computer verlässt.

**Anleitungen:** [Offline-Transkription](https://silowhisper.com/de/offline-transkription/) · [Interviews](https://silowhisper.com/de/interview-transkribieren/) · [SRT-Untertitel](https://silowhisper.com/de/srt-untertitel/) · [Vorlesungen](https://silowhisper.com/de/vorlesung-transkribieren/) · [Parakeet](https://silowhisper.com/de/parakeet-transkription/)

### Kostenlose Version und Pro

| | Kostenlos | Pro |
|---|---|---|
| Transkription, Aufnahme, Live-Untertitel | unbegrenzt | unbegrenzt |
| Warteschlange, Verlauf, Wörterbuch, Export | unbegrenzt | unbegrenzt |
| Sprechererkennung | 3-mal vollständig, danach die ersten 3 Minuten jeder Aufnahme | unbegrenzt |
| KI-Assistent | 3-mal vollständig, danach der Anfang des Textes (etwa 3 Minuten Sprache) | unbegrenzt |

Aufnahmen unter 3 Minuten, kurze Texte, Fehler und abgebrochene Aufgaben zählen nicht. Pro bezahlst du einmal, die Lizenz gilt für alle deine Computer. Der Schlüssel kommt per E-Mail, und die App prüft ihn offline. Aktueller Preis: **[silowhisper.com/pricing](https://silowhisper.com/pricing/)** (Englisch).

### ✨ Funktionen

| | |
|---|---|
| 🔒 **100 % lokal** | Audiodateien und Transkripte verlassen deinen Rechner nie. |
| ⚡ **Native GPU-Beschleunigung** | Schnelle Transkription über **Vulkan** unter Linux (AMD/Intel, mit CPU als Ausweichlösung; von NVIDIA wurde nur eine GeForce GT 1030 getestet), **Metal** unter macOS (Apple Silicon) und **Vulkan** unter Windows. |
| 🎧 **Aufnahme von Systemton und Mikrofon** | Nimmt den Ton des Computers (Online-Besprechungen, Browser, Vorlesungen) mit einem Klick auf. **Linux:** Systemton, Mikrofon oder beides über PipeWire `pw-record` / `pactl`. **macOS:** natives `ScreenCaptureKit` für den Systemton (macOS 13.0+, keine virtuellen Audiotreiber nötig) und CoreAudio für das Mikrofon. **Windows:** WASAPI (Systemton von jedem Ausgabegerät oder ein Mikrofon). |
| 🧠 **Integrierte Modellverwaltung** | Whisper-GGML-Modelle (`tiny`, `base`, `small`, `medium`, `large-v3-turbo`) und KI-Modelle direkt in der App herunterladen, wechseln und löschen. Beim ersten Start zeigt ein Einrichtungsbildschirm, wie viel Speicher dein Computer hat und welche Modelle passen. |
| 🍎 **Integrierte macOS-Spracherkennung (optional)** | Ab **macOS 26** kannst du statt Whisper die eingebaute Spracherkennung von Apple wählen, beim ersten Start oder später in den Einstellungen. Kein Modell-Download und deutlich schneller. **Nur Englisch und Deutsch (kein Polnisch)**, und **das Wörterbuch funktioniert damit nicht**, Namen und Fachbegriffe können also falsch geschrieben werden. Whisper bleibt Standard und transkribiert alle anderen Sprachen. |
| 🦜 **Parakeet-Engine (optional)** | Statt Whisper, für Computer ohne starke Grafikkarte. **NVIDIA Parakeet TDT 0.6B v3** läuft auf dem Prozessor und kennt 25 europäische Sprachen. In unseren Tests machte es weniger Fehler als Whisper Small und war auf dem Prozessor schneller. Ein Download (640 MB), Auswahl in den Einstellungen. Das Wörterbuch funktioniert damit nicht, Live-Untertitel macht weiterhin Whisper. |
| 🤖 **Offline-KI-Assistent** | **Zusammenfassung**, **Entscheidungen und Aufgaben** sowie **Textbereinigung** für jedes Transkript, mit Live-Ausgabe. Läuft mit dem mitgelieferten **llama.cpp** (`llama-server`) und GGUF-Modellen (**Qwen 2.5** 3B / 7B, das polnische **Bielik** 4.5B / 11B) oder über dein lokales **Ollama**, falls es läuft. Das Ergebnis lässt sich als **Markdown/TXT** oder **PDF** exportieren. |
| 💬 **Live-Untertitel (Test)** | Untertitel vom Mikrofon oder vom Ton des Computers, auf Wunsch mit Übersetzung ins Polnische, Englische oder Deutsche durch ein lokales KI-Modell. |
| 🎞️ **Viele Formate** | `.mp3` `.wav` `.m4a` `.ogg` `.opus` `.flac` `.aac` `.mp4` `.mov` `.mkv` `.webm` `.m4v` `.3gp` `.m4b` `.oga` `.mka` `.aiff` `.aif` `.caf`. AVI, WMA, AMR, TS und 5.1-Ton funktionieren nicht. |
| ⏱️ **Zeitstempel und Export in mehrere Formate** | Transkriptansicht mit Zeitstempeln und Export als **TXT**, **SRT**, **VTT**, **DOCX** oder **PDF** (volle Unicode-Unterstützung). |
| 🗣️ **Sprechererkennung** | Kennzeichnet vollständig offline, wer spricht. Zwei kleine Modelle werden beim ersten Einschalten heruntergeladen. Wenn du Mikrofon und Systemton zusammen aufnimmst, werden deine Stimme und die Gegenseite getrennt gekennzeichnet. |
| 📚 **Verlauf, Warteschlange und Wörterbuch** | Durchsuchbarer Transkriptverlauf auf deinem Computer, eine Warteschlange für viele Dateien oder einen ganzen Ordner und ein Wörterbuch für Namen und Fachbegriffe. |
| 🔄 **Automatische Updates** | Die App meldet eine neue Version und installiert sie nach deinem Klick. Gilt nicht für das `.tar.gz`-Paket. |
| 🌍 **Drei Sprachen** | Oberfläche auf Deutsch, Englisch oder Polnisch, automatisch anhand deines Systems erkannt. Erkennungssprache: 17 zur Auswahl oder automatisch. |
| 🛑 **Abbrechen** | Eine laufende Transkription lässt sich jederzeit stoppen. |
| 🧪 **Diagnose (freiwillig)** | Kopiert einen Bericht über deine Umgebung (ohne Inhalte der Aufnahmen) in die Zwischenablage und öffnet mit einem Klick ein GitHub-Issue. |

### Vergleich

| | SiloWhisper | Otter.ai | MacWhisper | Granola |
|---|---|---|---|---|
| Transkription auf dem eigenen Computer | ✅ immer | ❌ (Cloud) | ✅ (Cloud optional) | ❌ (Cloud) |
| KI-Zusammenfassungen mit lokalem Modell | ✅ integriert oder Ollama | – | ✅ mit Ollama oder LM Studio | ❌ (Cloud) |
| Desktop-App | Windows, macOS, Linux | Windows, macOS | macOS | Windows, macOS |
| Open Source | ✅ AGPL-3.0 | – | – | – |

<sub>Grundlage: öffentliche Seiten der jeweiligen Produkte, geprüft am 14. Dezember 2026. „–“ bedeutet, dass wir dort keine Angabe gefunden haben. Etwas ist veraltet? Bitte öffne ein Issue.</sub>

### Häufige Fragen

**Schickt SiloWhisper meine Aufnahmen in die Cloud?**
Nein. Die Transkription (whisper.cpp) und der KI-Assistent (llama.cpp oder dein lokales Ollama) laufen auf deinem Computer. Das Internet wird nur benötigt, um die App, die gewählten Modelle und eine Datei von einer eingegebenen Adresse herunterzuladen und beim Start auf GitHub nach einer neuen Version zu suchen (Aufnahmen und Transkripte werden nicht gesendet).

**Welche Sprachen werden unterstützt?**
Die Oberfläche gibt es auf Deutsch, Englisch und Polnisch. Für die Aufnahme wählst du eine von 17 Sprachen oder die automatische Erkennung: Deutsch, Englisch, Polnisch, Spanisch, Französisch, Italienisch, Portugiesisch, Niederländisch, Tschechisch, Slowakisch, Ukrainisch, Rumänisch, Ungarisch, Schwedisch, Dänisch, Norwegisch und Türkisch.

**Läuft es unter Windows 11, Apple Silicon und Linux?**
Linux (x86_64) und macOS ab Version 13 auf Apple Silicon werden unterstützt. Windows 10 und 11 (x64) werden unterstützt.

**Ist es kostenlos?**
Transkription, Aufnahme, Live-Untertitel und Export sind kostenlos und unbegrenzt. Sprechererkennung und KI-Assistent kannst du kostenlos ausprobieren; für die unbegrenzte Nutzung brauchst du [Pro](#kostenlose-version-und-pro), eine einmalige Zahlung. Der Code steht unter AGPL-3.0.

### 📦 Installation

> Verfügbar für **Linux**, **macOS (Apple Silicon)** und seit **v0.4.0** für **Windows (x64)**.

Lade die neueste Version (**v0.6.0**) unter **[Releases](https://github.com/hasz2k/SiloWhisper/releases)** herunter.

#### 🐧 Linux

Getestet unter CachyOS / Arch, Debian und Fedora.

**Voraussetzungen:**
- **glibc 2.39 oder neuer**: Ubuntu 24.04, Debian 13, Fedora 40 oder neuer sowie aktuelle Arch-basierte Systeme
- **Ein Prozessor mit AVX2** (die meisten PCs seit etwa 2013)
- **PipeWire** mit `pw-record` (Paket `pipewire` unter Arch, sonst `pipewire-utils` oder ein entsprechendes Paket), nötig für Aufnahmen
- **`pactl`** (Paket `libpulse` unter Arch, `pulseaudio-utils` unter Debian/Ubuntu/Fedora), zum Auflisten und Auswählen der Audioquellen
- **`webkit2gtk-4.1`**
- **Vulkan-Treiber**, z. B. `vulkan-radeon` / `vulkan-intel` (Arch) oder `mesa-vulkan-drivers` (Debian/Fedora) für AMD/Intel; ohne sie nutzt die App die CPU

> ⚠️ **NVIDIA: bisher nur mit einer GeForce GT 1030 getestet**, dort funktioniert die Transkription. Wenn du eine andere NVIDIA-Karte hast, teile dein Ergebnis (ob es läuft oder nicht) bitte mit. Einen 15-minütigen Test beschreibt **[TESTING.md](TESTING.md#deutsch)**.

**Archiv (x86_64, jede Distribution):**

```bash
tar -xzf silowhisper-0.6.0-linux-x86_64.tar.gz
./silowhisper
```

**AppImage:**

```bash
chmod +x SiloWhisper_0.6.0_amd64.AppImage
./SiloWhisper_0.6.0_amd64.AppImage
```

**Debian / Ubuntu:**

```bash
sudo apt install ./SiloWhisper_0.6.0_amd64.deb
```

**Fedora:**

```bash
sudo dnf install ./SiloWhisper-0.6.0-1.x86_64.rpm
```

#### 🍎 macOS (Apple Silicon)

**Voraussetzungen:**
- **macOS 13.0 (Ventura)** oder neuer auf **Apple Silicon (`arm64`: M1 / M2 / M3 / M4)**. Der integrierte KI-Assistent benötigt macOS 13.3 oder neuer.

Lade `SiloWhisper_0.6.0_aarch64.dmg` unter **[Releases](https://github.com/hasz2k/SiloWhisper/releases)** herunter, ziehe **SiloWhisper.app** nach `/Applications` und führe aus:

```bash
xattr -cr /Applications/SiloWhisper.app
```

> ℹ️ Die App ist nur ad hoc signiert. Deshalb muss vor dem ersten Start das Quarantäne-Attribut von Gatekeeper entfernt werden (`xattr -cr`). Um Systemton aufzunehmen, erlaube unter *Systemeinstellungen → Datenschutz & Sicherheit* die Aufnahme von **Bildschirm und Systemaudio**.

> ⚠️ **Umstieg von ai-transkrypt (v0.4.0 oder älter):** Beende die App und lösche `/Applications/ai-transkrypt.app`, bevor du SiloWhisper installierst. Modelle und Einstellungen bleiben erhalten, weil sie außerhalb der App gespeichert sind. Liegen beide Apps in `/Applications`, kann macOS die alte statt SiloWhisper öffnen, zum Beispiel über das Dock oder nach dem Erteilen einer Berechtigung. Eventuell musst du die Berechtigung für **Bildschirm- und Systemaudioaufnahme** erneut erteilen.

#### 🪟 Windows (x64)

Getestet unter Windows 10 und Windows 11 (x64) mit einer AMD Radeon RX 5500 XT.

**Was das Paket benötigt:**
- **Windows 10 oder Windows 11, 64 Bit (x64).** Windows on ARM wird nicht unterstützt.
- **Eine Grafikkarte mit Vulkan-Treiber. Das ist Pflicht.** Die App lädt `vulkan-1.dll`, die mit dem normalen Grafiktreiber von AMD, NVIDIA oder Intel kommt. Ohne sie startet die App nicht. Falls sich die App nicht öffnet, aktualisiere zuerst den Grafiktreiber. Von NVIDIA wurde bisher nur eine GeForce GT 1030 getestet.
- **Microsoft Edge WebView2 Runtime.** Windows 11 und ein aktuelles Windows 10 haben sie bereits. Fehlt sie, lädt das Installationsprogramm sie herunter; dann ist bei der ersten Installation eine Internetverbindung nötig.
- **Etwa 170 MB Speicherplatz** für die App, dazu die Whisper-Modelle, die du herunterlädst (`small` hat zum Beispiel 465 MB).

**Was das Paket nicht benötigt:**
- **Keine Administratorrechte.** Die App wird für den aktuellen Benutzer nach `%LOCALAPPDATA%\SiloWhisper` installiert.
- **Kein Visual C++ Redistributable.** Die nötigen Microsoft-Laufzeitdateien (`msvcp140.dll`, `vcruntime140.dll`, `vcruntime140_1.dll`) werden neben der App installiert.
- **Kein CUDA, kein Python, keine zusätzlichen Audiotreiber.**

**Microsoft Store (am einfachsten):** Installiere **[Silowhisper](https://apps.microsoft.com/detail/9NW2HPJ9DC8S)** oder gib `winget install 9NW2HPJ9DC8S -s msstore` ein. Diese Version signiert Microsoft, deshalb gibt es keine SmartScreen-Warnung, und Updates installiert der Store.

**Installationsdatei von GitHub:**

1. Lade `SiloWhisper_0.6.0_x64-setup.exe` unter **[Releases](https://github.com/hasz2k/SiloWhisper/releases)** herunter.
2. Starte die Datei. Windows zeigt **„Der Computer wurde durch Windows geschützt“** (SmartScreen), weil das Installationsprogramm nicht mit einem Zertifikat signiert ist. Klicke auf **Weitere Informationen** und dann auf **Trotzdem ausführen**.
3. Starte **SiloWhisper** über das Startmenü.

Zum Deinstallieren: *Einstellungen → Apps → Installierte Apps → SiloWhisper*.

> ⚠️ **Umstieg von ai-transkrypt (v0.4.0 oder älter):** Das Installationsprogramm von SiloWhisper entfernt die alte App nicht, daher stehen unter *Installierte Apps* beide. Deinstalliere dort nach der Installation von SiloWhisper **ai-transkrypt**. Falls das Deinstallationsprogramm anbietet, die Anwendungsdaten zu löschen, setze dort **kein** Häkchen: SiloWhisper verwendet dieselben Modelle und Einstellungen.

> ℹ️ Die **erste Transkription kann einige Minuten dauern**, weil der Grafiktreiber den GPU-Code einmalig vorbereitet. Spätere Transkriptionen sind deutlich schneller.
>
> ℹ️ Die Aufnahme von **Systemton** funktioniert mit jedem Ausgabegerät. Auch die **Mikrofonaufnahme** funktioniert (getestet mit USB- und Bluetooth-Headsets).

Whisper- und KI-Modelle werden über die integrierte Modellverwaltung in dein Benutzerdatenverzeichnis (Unterordner `models/`) geladen. Nur der Download braucht eine Internetverbindung; danach laufen Transkription und KI-Assistent vollständig offline. Beim Start fragt die App außerdem bei GitHub nach, ob es eine neue Version gibt; ohne Internet überspringt sie diese Prüfung.

### 🎙️ Verwendung

1. Starte die App. Der Einrichtungsbildschirm zeigt, welche Modelle zu deinem Computer passen: Lade ein Whisper-Modell (z. B. `small` oder `large-v3-turbo`) und optional ein KI-Modell herunter. Später kannst du Modelle in der **Modellverwaltung** wechseln oder löschen.
2. Wähle die Sprache der Aufnahme oder die automatische Erkennung.
3. **Öffne eine Datei** (Audio oder Video) oder **nimm Ton auf**, mit einem Klick. Wähle zuerst die Quelle: **Systemton**, **Mikrofon** oder beides zusammen.
4. Starte die Transkription. Du kannst sie jederzeit abbrechen.
   Für Untertitel während einer Besprechung oder eines Videos öffne **Live-Untertitel**, wähle die Tonquelle und bei Bedarf die Sprache der Übersetzung.
5. Prüfe das Ergebnis mit Zeitstempeln und exportiere es als **`.txt`**, **`.srt`**, **`.vtt`**, **`.docx`** oder **`.pdf`**.
6. Öffne bei Bedarf den **KI-Assistenten** für eine Zusammenfassung, eine Liste der Entscheidungen und Aufgaben oder einen bereinigten Text und exportiere das Ergebnis als `.md` / `.txt` oder `.pdf`.

### 🛠️ Aus dem Quellcode bauen

#### Voraussetzungen für die Entwicklung

- **Node.js ≥ 20** und **npm**
- **Rust** (stabile Toolchain über [rustup](https://rustup.rs): `cargo`, `rustc`)
- **Abhängigkeiten unter Linux:** `webkit2gtk-4.1`, `openssl`, `libappindicator-gtk3` / `libayatana-appindicator`, `librsvg`, `pipewire`, `cmake`, `clang`, `shaderc` / Vulkan-Header
- **Abhängigkeiten unter macOS:** **Xcode Command Line Tools** (SDK für macOS 13.0+) und `cmake`
- **Abhängigkeiten unter Windows:** **Visual Studio 2022 Build Tools** mit der Workload *Desktopentwicklung mit C++* (MSVC und Windows SDK), die Rust-Toolchain `stable-x86_64-pc-windows-msvc`, das **[Vulkan SDK](https://vulkan.lunarg.com/sdk/home)** (setzt `VULKAN_SDK`), **CMake** und **LLVM** (setze `LIBCLANG_PATH`, z. B. `C:\Program Files\LLVM\bin`)

**Arch / CachyOS:**

```bash
sudo pacman -S --needed base-devel webkit2gtk-4.1 openssl libappindicator-gtk3 librsvg pipewire clang cmake
```

#### Im Entwicklungsmodus starten

```bash
git clone https://github.com/hasz2k/SiloWhisper.git
cd SiloWhisper
npm install
./scripts/fetch-llama.sh   # llama-server für den KI-Assistenten (Vulkan / Metal)
./scripts/build-diarize.sh # Hilfsprogramm für die Sprechererkennung (sherpa-onnx)
npm run tauri dev
```

`scripts/fetch-llama.sh` lädt die offizielle llama.cpp-Version für deine Plattform nach `src-tauri/binaries/` und `src-tauri/resources/llama-libs/` (beide von Git ignoriert). Das ist vor `tauri dev` / `tauri build` nötig. `scripts/build-diarize.sh` baut das Hilfsprogramm für die Sprechererkennung aus `sidecars/diarize` nach `src-tauri/binaries/` (ebenfalls nötig).

**Windows (PowerShell):**

```powershell
winget install Kitware.CMake LLVM.LLVM
git clone https://github.com/hasz2k/SiloWhisper.git
cd SiloWhisper
$env:CARGO_TARGET_DIR = "C:\t"   # kurzer Pfad: MSVC scheitert an Pfaden über etwa 260 Zeichen
npm install
powershell -ExecutionPolicy Bypass -File scripts\fetch-llama.ps1
powershell -ExecutionPolicy Bypass -File scripts\build-diarize.ps1
npm run tauri dev
```

Unter Windows kopiert `scripts/fetch-llama.ps1` außerdem die Visual-C++-Laufzeit-DLLs aus deiner Visual-Studio-Installation nach `src-tauri/resources/vcruntime/` (von Git ignoriert), damit das Installationsprogramm sie mitliefern kann.

#### Produktions-Build

```bash
npm run tauri build
```

Die Pakete landen in `src-tauri/target/release/bundle/`. Unter Windows liegt das Installationsprogramm, wenn `CARGO_TARGET_DIR` wie oben gesetzt ist, in `C:\t\release\bundle\nsis\`.

### 🧰 Technik

| Schicht | Technologie |
|---|---|
| Desktop-Rahmen | [Tauri v2](https://tauri.app) |
| Frontend | React 19 |
| Backend | Rust |
| Spracherkennung | [whisper-rs](https://github.com/tazz4843/whisper-rs) / [whisper.cpp](https://github.com/ggerganov/whisper.cpp) + Vulkan / CPU (Linux) / Metal (macOS) / Vulkan (Windows) |
| Audioaufnahme | PipeWire `pw-record` + `pactl` (Linux) / `ScreenCaptureKit` (macOS) / WASAPI über `cpal` (Windows) |
| KI-Assistent | [llama.cpp](https://github.com/ggml-org/llama.cpp) `llama-server` als Begleitprogramm (Vulkan / Metal) oder lokales [Ollama](https://ollama.com) |

### 🗺️ Entwicklungsplan

SiloWhisper folgt einem **Open-Core**-Modell: Die eigentliche Desktop-App bleibt kostenlos und unter AGPL-3.0 quelloffen; Pro hebt die Grenzen bei Sprechererkennung und KI-Assistent auf.

- [x] **Phase 1 (v0.1.x-beta): Grundfunktionen und Stabilisierung**
  - [x] Lokale Transkription von Audio- und Videodateien (whisper.cpp + Vulkan / Metal)
  - [x] Aufnahme des Systemtons über PipeWire (Linux) und ScreenCaptureKit (macOS)
  - [x] Portierung auf macOS Apple Silicon (`.app` / `.dmg`)
  - [x] Export als TXT und PDF
  - [x] Abbrechen laufender Aufgaben
  - [x] Freiwillige Diagnose
- [x] **Phase 2 (v0.2.0): Ausbau als Open Source**
  - [x] Automatische Sprache der Oberfläche nach Systemsprache (`pl`, sonst `en`)
  - [x] Verwaltung der Whisper-Modelle in der App (`tiny`, `base`, `small`, `medium`, `large-v3-turbo`)
  - [x] Zeitstempel und Untertitel-Export als `.srt` / `.vtt`
  - [x] Auswahl der Audioquelle unter Linux (Systemton oder Mikrofon)
  - [x] Weitere Linux-Pakete: `.rpm` und `.tar.gz`
- [x] **Phase 3 (v0.3.x): Offline-KI-Assistent**
  - [x] Zusammenfassungen, Entscheidungen und Aufgaben sowie Textbereinigung, vollständig lokal (llama.cpp oder Ollama)
  - [x] Verwaltung der KI-Modelle mit Qwen 2.5 und dem polnischen Bielik
  - [x] Modellauswahl beim ersten Start nach verfügbarem RAM / VRAM
- [x] **Phase 4 (v0.4.0): Windows**
  - [x] Offizielles Installationsprogramm für Windows (x64) mit Vulkan-Beschleunigung
  - [x] Aufnahme von Systemton und Mikrofon über WASAPI
  - [x] Mikrofonaufnahme unter macOS (CoreAudio)
- [x] **Phase 5 (v0.4.5): Besprechungen und Bibliothek**
  - [x] Mikrofon und Systemton gleichzeitig aufnehmen
  - [x] Sprechererkennung
  - [x] Transkriptverlauf mit Suche
  - [x] Warteschlange für viele Dateien
  - [x] Wörterbuch für Namen und Fachbegriffe
  - [x] Zeitstempel für einzelne Wörter
  - [x] DOCX-Export
  - [x] Automatische Updates
- [x] **Phase 6 (v0.5.0): Deutsch und macOS-Spracherkennung**
  - [x] Deutsche Oberfläche und Deutsch als Erkennungssprache
  - [x] Optionale integrierte Apple-Spracherkennung ab macOS 26 (Englisch und Deutsch)
  - [x] Unterstützung für SiloWhisper-Pro-Lizenzschlüssel
- [x] **Phase 7 (v0.5.1): Live-Untertitel und Pro**
  - [x] Live-Untertitel von Mikrofon und Systemton (Testfunktion)
  - [x] Übersetzung der Untertitel mit einem lokalen KI-Modell
  - [x] Neue Oberfläche mit vier Bildschirmen
  - [x] Wahl der Grafikkarte
  - [x] SiloWhisper Pro
- [x] **Phase 8 (v0.5.2): Parakeet und Besprechungsstatistik**
  - [x] Sprach-Engine Parakeet v3 für den Prozessor
  - [x] 17 Aufnahmesprachen
  - [x] Besprechungsstatistik im Fenster, in PDF und DOCX
  - [x] Kennzeichnung von KI-Text
- [x] **Phase 9 (v0.5.3): Transkript-Editor und Notizen**
  - [x] Transkript in der App korrigieren, gespeichert im Verlauf
  - [x] Formatierte Notiz pro Aufnahme, Export als PDF, DOCX und TXT
  - [x] Eigene Frage an den KI-Assistenten zur Aufnahme
- [x] **Phase 10 (v0.6.0): Wiedergabe und Gespräch**
  - [x] Wiedergabe ab einem angeklickten Wort
  - [x] Nachfragen zur Aufnahme
  - [x] Opus, WEBM, MOV und weitere Formate
  - [x] Rettung unterbrochener Aufnahmen und ein Ordner für Aufnahmen

### 🐛 Fehler melden

Bitte öffne ein Issue in den **[GitHub Issues](https://github.com/hasz2k/SiloWhisper/issues)**. Mit der integrierten **Diagnose**-Schaltfläche kopierst du einen Bericht über deine Umgebung (Betriebssystem, Kernel, Desktop-Sitzung, GPU, Audioserver, Modellstatus) und fügst ihn in das Issue ein. Der Bericht enthält nie deine Aufnahmen oder Transkripte.

### 📄 Lizenz

Die Open-Source-Ausgabe steht unter der **GNU Affero General Public License v3.0 (AGPL-3.0)**. Einzelheiten in der Datei [LICENSE](LICENSE).

Das optionale Sprachmodell Parakeet ist [parakeet-tdt-0.6b-v3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3) von NVIDIA, Lizenz [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), vom Projekt sherpa-onnx in ONNX int8 umgewandelt. NVIDIA unterstützt SiloWhisper nicht offiziell.
