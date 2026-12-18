# Napisy na żywo (test): plan wdrożenia

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Podgląd tekstu w trakcie nagrywania (Whisper kawałkami po pauzach) w paczce SiloWhisper Beta na Maca.

**Architecture:** Nagrywanie zostaje bez zmian. Nowy moduł `live` czyta rosnący plik WAV (albo dwa przy nagraniu
mieszanym), składa próbki 16 kHz, tnie po pauzach (Silero VAD), przepisuje Whisperem w osobnym wątku i wysyła
zdarzenie `live-caption` do interfejsu.

**Tech Stack:** Rust (Tauri 2, whisper-rs 0.16, hound), React + TypeScript.

**Spec:** `docs/superpowers/specs/2026-12-18-napisy-na-zywo-design.md`

## Global Constraints
- Kawałek: najwcześniej przy 3 s dźwięku; wysyłany po pauzie ok. 0,5 s po mowie albo przy 10 s (cięcie w najdłuższej pauzie, bez pauzy na 10 s).
- Sama cisza nie trafia do Whispera.
- Kawałki nie zachodzą na siebie; powtórzony początek (do 5 słów) równy końcowi poprzedniego tekstu jest usuwany.
- Stop: najpierw kończy się tryb na żywo (wątek i model zwolnione), potem nagrywanie jak dziś.
- Nagrywanie i pełna transkrypcja po Stop bez zmian w zachowaniu.
- Teksty interfejsu w PL/EN/DE (`npm run test:i18n` przechodzi). Komentarze w kodzie po polsku, commity po angielsku.
- Windows w tej paczce: tryb na żywo niedostępny (przełącznik ukryty).

## Review Focus
1. Plik WAV jeszcze bez nagłówka albo z niepełną ostatnią próbką → czytnik czeka, nie zwraca błędu ani śmieci (test w zad. 1).
2. Nagłówek WAV inny niż 44 bajty (pw-record/libsndfile dopisuje chunki) → szukanie chunku `data` (test w zad. 1).
3. Mikrofon 48 kHz (lub 44,1 kHz) → przeliczenie do 16 kHz, długość zgodna (test w zad. 1).
4. Sprzęt nie nadąża (Whisper dłużej niż kawałek) → wątek nie blokuje nagrywania, kolejne kawałki czekają w buforze, stop działa najpóźniej po bieżącym kawałku (test ręczny w zad. 5, sprawdzić że Stop nie wisi).
5. Długa cisza / sama muzyka → brak zdarzeń, bufor nie rośnie bez końca (test w zad. 2: `Cut::Drop`).

---

### Task 1: Czytnik rosnącego WAV + przeliczanie do 16 kHz

**Files:**
- Create: `src-tauri/src/commands/live/wav_tail.rs` (testy w tym samym pliku, `#[cfg(test)]`)
- Create: `src-tauri/src/commands/live/mod.rs` (na razie `pub mod wav_tail; pub mod chunker;`)
- Modify: `src-tauri/src/commands/mod.rs` (`pub mod live;`)

**Interfaces:**
- Produces: `pub struct WavTail` z `pub fn new(path: PathBuf) -> Self` i `pub fn read_new(&mut self) -> std::io::Result<Vec<f32>>` (zwraca nowe próbki już jako mono 16 kHz f32; pusty Vec, gdy brak nowych danych lub nagłówek jeszcze niekompletny; brak pliku = pusty Vec, nie błąd).
- Produces: `pub fn resample_to_16k(samples: &[f32], rate: u32) -> Vec<f32>` (liniowa interpolacja; 16000 → kopia).

- [ ] **Step 1: Testy** (pliki tworzone w `std::env::temp_dir()` z unikalną nazwą):
  - `reads_samples_appended_in_parts`: hound zapisuje 16 kHz s16 mono, `flush()` po 1000 próbek → `read_new` zwraca 1000; po dopisaniu kolejnych 500 → 500.
  - `waits_for_incomplete_header`: plik ma 20 bajtów → `read_new` == pusty; potem pełny plik → próbki.
  - `odd_trailing_byte_is_kept_for_next_read`: dopisany 1 bajt próbki → nie zwracany, po dopisaniu drugiego bajtu → 1 próbka.
  - `finds_data_chunk_after_extra_chunk`: ręcznie zbudowany nagłówek z chunkiem `LIST` (np. 26 bajtów) przed `data` → poprawne próbki.
  - `stereo_48k_is_mixed_and_resampled`: 4800 ramek stereo 48 kHz → 1600 próbek (±1).
  - `resample_16k_is_identity`, `resample_48k_len`: 48000 próbek → 16000 (±1).
- [ ] **Step 2:** `cargo test --manifest-path src-tauri/Cargo.toml live::wav_tail` → FAIL (brak modułu).
- [ ] **Step 3:** Implementacja: parsowanie RIFF chunków do `data` (z `fmt `: kanały, rate, bity; obsługa 16-bit int i 32-bit float), pamiętanie offsetu i niepełnych bajtów; rozmiar z nagłówka ignorowany (w trakcie zapisu jest nieaktualny).
- [ ] **Step 4:** Testy → PASS.
- [ ] **Step 5:** Commit `feat(live): tail a growing WAV file and resample to 16 kHz`.

### Task 2: Decyzja o cięciu i usuwanie powtórzeń

**Files:**
- Create: `src-tauri/src/commands/live/chunker.rs` (testy w pliku)

**Interfaces:**
- Produces: `pub enum Cut { Wait, Drop(usize), Emit(usize) }` (liczby = próbki 16 kHz od początku bufora).
- Produces: `pub fn choose_cut(len: usize, speech: &[(usize, usize)]) -> Cut` (speech = przedziały mowy w próbkach z `vad::detect_speech`). Stałe: `MIN_LEN = 3 s`, `MAX_LEN = 10 s`, `PAUSE = 0,5 s`, `KEEP_TAIL = 0,5 s` (przy Drop zostaje ostatnie 0,5 s).
- Produces: `pub fn strip_repeat(prev: &str, next: &str) -> String` (usuwa z początku `next` najdłuższy ciąg 1–5 słów równy końcówce `prev`, porównanie bez wielkości liter i interpunkcji; zwraca przycięty tekst).

- [ ] **Step 1: Testy:**
  - `short_buffer_waits`: len 2 s, mowa cała → `Wait`.
  - `silence_only_drops_all_but_tail`: len 4 s, brak mowy → `Drop(4s − 0,5s)`.
  - `pause_after_speech_emits`: len 4 s, mowa 0–3 s → `Emit(3 s + 0,25 s)` (koniec mowy + połowa pauzy, nie dalej niż len).
  - `speech_until_end_waits`: len 5 s, mowa 0–5 s → `Wait`.
  - `max_len_cuts_in_longest_gap`: len 10 s, mowa 0–4 s i 4,6–10 s → `Emit(4,3 s)`.
  - `max_len_without_gap_cuts_at_max`: len 10,5 s, mowa 0–10,5 s → `Emit(10 s)`.
  - `strip_repeat_removes_overlap`: ("Ala ma kota.", "ma kota i psa") → "i psa"; ("", "x") → "x"; ("Ala", "Ola ma") → "Ola ma".
- [ ] **Step 2:** `cargo test ... live::chunker` → FAIL.
- [ ] **Step 3:** Implementacja.
- [ ] **Step 4:** PASS.
- [ ] **Step 5:** Commit `feat(live): chunking rule and repeat stripping`.

### Task 3: Wątek na żywo i komendy Tauri

**Files:**
- Modify: `src-tauri/src/commands/live/mod.rs` (wątek, stan, komendy)
- Modify: `src-tauri/src/commands/transcribe.rs` (wydzielić `pub(crate) fn resolve_whisper_model(models_dir: &Path, model_id: Option<&str>) -> Option<PathBuf>` z `transcribe_inner` i użyć tam; zachowanie bez zmian)
- Modify: `src-tauri/src/commands/capture.rs` + `capture_macos.rs`, `capture_linux.rs`, `capture_windows.rs`, `capture_unsupported.rs`: `pub fn live_files(state: &CaptureState) -> Vec<PathBuf>` (pliki zapisywane teraz: pojedyncze nagranie → jeden, mieszane → mikrofon i system; Windows i unsupported → pusty Vec) oraz `pub const LIVE_SUPPORTED: bool` (true: macOS, Linux)
- Modify: `src-tauri/src/lib.rs` (rejestracja komend, `.manage(LiveState::default())`)

**Interfaces:**
- Consumes: `WavTail`, `choose_cut`, `strip_repeat`, `vad::detect_speech`, `resolve_whisper_model`.
- Produces komendy: `live_supported() -> bool`; `start_live(app, model_id: Option<String>, language: String, vocabulary: Option<String>) -> Result<(), String>` (wołane po udanym `start_system_capture`; błąd gdy nic się nie nagrywa); `stop_live(state) -> ()` (ustawia flagę, czeka na wątek; bezpieczne gdy nie działa).
- Produces zdarzenie `live-caption`: `{ text: String, audioMs: u64, processMs: u64 }` (serde `rename_all = "camelCase"`).
- Produces zdarzenie `live-error`: `String` (np. brak modelu); wątek się wtedy kończy, nagrywanie trwa dalej.

- [ ] **Step 1: Test** `live::tests::run_on_file_produces_text` (`#[ignore]`, wymaga modelu: ścieżka z `SILOWHISPER_TEST_MODEL`, plik `08-KKBaczynski-...-16k.wav` z katalogu repo): wydziel rdzeń pętli jako `fn run_loop(sources: Vec<WavTail>, whisper: &WhisperContext, vad_model: &Path, language: &str, prompt: Option<&str>, stop: &AtomicBool, emit: impl FnMut(Caption))` z warunkiem końca „stop ustawiony i bufor przetworzony”; test ustawia stop od razu i sprawdza, że zebrany tekst ma > 50 znaków i zawiera „Baczyński” albo inne słowo z nagrania.
- [ ] **Step 2:** Uruchom test (`--ignored`) → FAIL.
- [ ] **Step 3:** Implementacja: pętla co 500 ms czyta wszystkie źródła, sumuje (wyrównanie od początku, clamp −1…1) do bufora; gdy bufor ≥ 3 s: VAD na buforze → `choose_cut`; przy `Emit(n)` Whisper (greedy, `no_context`, `single_segment(false)`, prompt = słownik + ostatnie ~200 znaków tekstu), tekst przez `strip_repeat`, emit z czasem; puste wyniki pomijane. Wątek trzyma jeden `WhisperContext` przez całą sesję. Stan: `LiveState { stop: Arc<AtomicBool>, handle: Mutex<Option<JoinHandle<()>>> }`. Abort Whispera tą samą flagą stop (jak `abort_callback_trampoline`).
- [ ] **Step 4:** Test → PASS; `cargo test --manifest-path src-tauri/Cargo.toml` całość → PASS (ten sam wynik co przed zmianą + nowe).
- [ ] **Step 5:** Commit `feat(live): background live captions worker and commands`.

### Task 4: Interfejs

**Files:**
- Modify: `src/lib/tauri.ts` (`liveSupported()`, `startLive(modelId, language, vocabulary)`, `stopLive()`, typ `LiveCaption`)
- Create: `src/components/LiveCaptions.tsx` (panel: przewijany tekst, na dole „kawałek X s, przetworzony w Y s”; przy Y > X kolor ostrzegawczy)
- Modify: `src/App.tsx` (checkbox „Napisy na żywo (test)” przy przycisku nagrywania, widoczny gdy `liveSupported`, zapamiętany w localStorage; `handleStartCapture` → po starcie `startLive`, błąd startLive pokazany, nagrywanie trwa; `handleStopCapture` → najpierw `stopLive()`; nasłuch `live-caption`/`live-error`; panel czyszczony przy nowym nagraniu)
- Modify: plik tłumaczeń (`src/i18n.ts`): klucze `liveToggle`, `liveWaiting`, `liveChunkInfo` (z `{audio}` i `{proc}`), `liveError`

- [ ] **Step 1:** `npm run build` i `npm run test:i18n` → PASS po zmianach.
- [ ] **Step 2:** Commit `feat(live): live captions toggle and panel`.

### Task 5: Sprawdzenie na Linuksie i paczka na Maca

- [ ] **Step 1:** `npm run tauri dev` na Linuksie, nagrywanie dźwięku systemowego z odtwarzanym nagraniem (np. `oppman-kot-w-butach.mp3` w odtwarzaczu), napisy na żywo włączone: tekst się pojawia, Stop nie wisi, plik trafia do kolejki i pełna transkrypcja działa. Zapisać czasy przetwarzania.
- [ ] **Step 2:** Przegląd pomocnikiem (`git diff main... | helper review -` i `helper judge` dla ryzyk z Review Focus), triage.
- [ ] **Step 3:** `./scripts/build-mac.sh` → Beta zainstalowana; właściciel testuje film z przeglądarki.
