import { invoke } from "@tauri-apps/api/core";
import type { NoteBlock } from "./note";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";

/**
 * Zapis do schowka po stronie natywnej. WebKit na macOS odrzuca
 * navigator.clipboard, gdy od kliknięcia minęło za dużo czasu
 * (np. po wolnym get_diagnostic_logs), więc nie polegamy na API przeglądarki.
 */
export async function copyToClipboard(text: string): Promise<void> {
  try {
    await writeText(text);
  } catch {
    await navigator.clipboard.writeText(text);
  }
}

export type WhisperModelInfo = {
  id: string;
  name: string;
  filename: string;
  approx_size_mb: number;
  installed: boolean;
  installed_size_mb: number | null;
  /** Szacowana pamięć w trakcie pracy (GB). */
  memory_gb: number;
  fit: Fit;
};

/** Czy model zmieści się w tym komputerze (szacunek z backendu). */
export type Fit = "ok" | "tight" | "insufficient" | "unknown";

export type SystemInfo = {
  ram_gb: number;
  gpu_vram_gb: number | null;
  /** Apple Silicon: GPU dzieli pamięć z CPU. */
  unified_memory: boolean;
};

export async function getSystemInfo(): Promise<SystemInfo> {
  return invoke<SystemInfo>("get_system_info");
}

/** Prefiks wyboru modelu z Ollamy (reszta identyfikatorów to modele GGUF). */
export const OLLAMA_ID_PREFIX = "ollama:";

export type OllamaModelInfo = {
  /** `ollama:<nazwa>` — tak zapisujemy wybór użytkownika. */
  id: string;
  name: string;
  size_gb: number;
  memory_gb: number;
  fit: Fit;
};

/** Karta graficzna do obliczeń; `id` to zapisywany wybór (`""` = automatycznie, `"cpu"` = procesor). */
export type ComputeDevice = {
  id: string;
  name: string;
  memory_gb: number;
};

export async function listComputeDevices(): Promise<ComputeDevice[]> {
  return invoke<ComputeDevice[]>("list_compute_devices");
}

/** Karta ma za mało pamięci na model Whisper (albo mieści go na styk). */
export type LowMemory = {
  device: string;
  device_gb: number;
  needed_gb: number;
};

/** null: model się zmieści albo liczy procesor. */
export async function checkDeviceMemory(modelId: string, device: string): Promise<LowMemory | null> {
  return invoke<LowMemory | null>("check_device_memory", { modelId, device });
}

export async function listOllamaModels(): Promise<OllamaModelInfo[]> {
  return invoke<OllamaModelInfo[]>("list_ollama_models");
}

export type TranscriptWord = {
  start_ms: number;
  end_ms: number;
  text: string;
  /** Średnie prawdopodobieństwo tokenów słowa (0–1). */
  p: number;
};

export type TranscriptSegment = {
  start_ms: number;
  end_ms: number;
  text: string;
  /** Słowa ze znacznikami czasu; puste, gdy whisper ich nie podał. */
  words: TranscriptWord[];
  /** Numer mówcy z rozpoznawania mówców (0, 1, …); brak, gdy go nie było. */
  speaker?: number | null;
  /** Ścieżka nagrania „mikrofon + dźwięk systemowy”, z której pochodzi segment; brak przy zwykłych plikach. */
  track?: "mic" | "system" | null;
};

export type TranscriptionResult = {
  text: string;
  segments: TranscriptSegment[];
  /** Wersja darmowa: mówcy rozpoznani tylko do tej chwili (ms). */
  speakers_limit_ms?: number;
  /** Język nagrania: wybrany albo wykryty przez Whispera. */
  language?: string;
};

/** Licencja Pro (dane z podpisanego klucza). */
export type LicenseInfo = {
  id: string;
  name: string;
  email: string;
  issued: string;
};

export async function licenseStatus(): Promise<LicenseInfo | null> {
  return invoke<LicenseInfo | null>("license_status");
}

export async function licenseActivate(text: string): Promise<LicenseInfo> {
  return invoke<LicenseInfo>("license_activate", { text });
}

export async function licenseRemove(): Promise<void> {
  return invoke("license_remove");
}

export type AudioSource = {
  id: string;
  name: string;
  kind: "system" | "mic" | string;
};

export async function transcribeFile(
  path: string,
  language: string = "pl",
  modelId?: string,
  vocabulary?: string,
  vad: boolean = true,
  diarize: boolean = false,
  numSpeakers?: number,
  engine: Engine = "whisper",
  device?: string
): Promise<TranscriptionResult> {
  return invoke<TranscriptionResult>("transcribe_file", {
    path,
    language,
    modelId,
    vocabulary,
    vad,
    diarize,
    numSpeakers,
    engine,
    device,
  });
}

/** Silnik rozpoznawania mowy: Whisper, Parakeet (procesor, bez słownika) albo wbudowany silnik macOS 26+ (tylko EN/DE, bez słownika). */
export type Engine = "whisper" | "parakeet" | "apple";

/** Języki, które przepisuje silnik macOS (reszta idzie do Whispera). */
export const APPLE_LANGUAGES = ["en", "de"];

/** Czy silnik macOS działa na tym komputerze (macOS 26 lub nowszy). */
export async function appleSpeechAvailable(): Promise<boolean> {
  return invoke<boolean>("apple_speech_available").catch(() => false);
}

export async function cancelTranscription(): Promise<void> {
  return invoke("cancel_transcription");
}

export async function exportTxt(
  content: string,
  defaultName: string
): Promise<string> {
  return invoke<string>("export_txt", { content, defaultName });
}

export async function exportSrt(
  segments: TranscriptSegment[],
  defaultName: string,
  speakerNames?: string[]
): Promise<string> {
  return invoke<string>("export_srt", { segments, defaultName, speakerNames });
}

export async function exportVtt(
  segments: TranscriptSegment[],
  defaultName: string,
  speakerNames?: string[]
): Promise<string> {
  return invoke<string>("export_vtt", { segments, defaultName, speakerNames });
}

export async function exportPdf(
  content: string,
  defaultName: string
): Promise<string> {
  return invoke<string>("export_pdf", { content, defaultName });
}

export async function exportDocx(
  content: string,
  defaultName: string
): Promise<string> {
  return invoke<string>("export_docx", { content, defaultName });
}

export async function exportNotePdf(blocks: NoteBlock[], defaultName: string): Promise<string> {
  return invoke<string>("export_note_pdf", { blocks, defaultName });
}

export async function exportNoteDocx(blocks: NoteBlock[], defaultName: string): Promise<string> {
  return invoke<string>("export_note_docx", { blocks, defaultName });
}

/** Notatka zapisana przy wpisie: dokument edytora (JSON) i modele AI, których tekst w niej jest. */
export type SavedNote = { content: string; ai_model: string | null };

export async function noteGet(id: number): Promise<SavedNote | null> {
  return invoke<SavedNote | null>("note_get", { id });
}

/** Zapisuje notatkę, null ją usuwa. Zwraca false, gdy wpisu już nie ma. */
export async function noteSave(id: number, note: SavedNote | null): Promise<boolean> {
  return invoke<boolean>("note_save", { id, note });
}

export type HistorySummary = {
  id: number;
  /** Milisekundy od 1970-01-01 (UTC). */
  created_at: number;
  file_name: string;
  language: string;
  model_id: string;
  duration_ms: number;
  snippet: string;
};

export type HistoryEntry = {
  id: number;
  created_at: number;
  file_name: string;
  language: string;
  model_id: string;
  text: string;
  segments: TranscriptSegment[];
  /** Nazwy mówców wpisane przez użytkownika, po numerze mówcy. */
  speaker_names: Record<number, string>;
  /** Wynik rozpoznawania sprzed poprawek; null, gdy nic nie poprawiono. */
  original: { text: string; segments: TranscriptSegment[] } | null;
  /** Plik nagrania; null, gdy go nie ma. */
  audio_path: string | null;
};

/** Pliki i foldery -> lista plików audio/wideo (foldery bez podfolderów, bez powtórzeń). */
export async function expandMediaPaths(paths: string[]): Promise<string[]> {
  return invoke<string[]>("expand_media_paths", { paths });
}

export async function historyAdd(entry: {
  file_name: string;
  language: string;
  model_id: string;
  text: string;
  segments: TranscriptSegment[];
  audio_path: string;
}): Promise<number> {
  return invoke<number>("history_add", { entry });
}

export type HistorySort = "newest" | "used" | "name";

export async function historyList(query?: string, sort?: HistorySort): Promise<HistorySummary[]> {
  return invoke<HistorySummary[]>("history_list", { query, sort });
}

export async function historyGet(id: number): Promise<HistoryEntry> {
  return invoke<HistoryEntry>("history_get", { id });
}

/** Zapisuje poprawki; false, gdy wpisu już nie ma. */
export async function historyUpdate(
  id: number,
  update: Pick<HistoryEntry, "text" | "segments" | "speaker_names">
): Promise<boolean> {
  return invoke<boolean>("history_update", { id, update });
}

export async function historyDelete(id: number): Promise<boolean> {
  return invoke<boolean>("history_delete", { id });
}

export async function historyClear(): Promise<void> {
  return invoke("history_clear");
}

/** Gra plik od `ms`. Zwraca długość nagrania; null, gdy przyszło nowsze polecenie. */
export async function playbackPlay(path: string, ms: number): Promise<number | null> {
  return invoke<number | null>("playback_play", { path, ms });
}

/** `release`: nagranie zamknięte, program zwalnia pamięć. */
export async function playbackStop(release: boolean): Promise<void> {
  return invoke("playback_stop", { release });
}

export async function checkModel(): Promise<boolean> {
  return invoke<boolean>("check_model");
}

export async function listModels(): Promise<WhisperModelInfo[]> {
  return invoke<WhisperModelInfo[]>("list_models");
}

export async function downloadModel(modelId: string = "small"): Promise<string> {
  return invoke<string>("download_model", { modelId });
}

export async function deleteModel(modelId: string): Promise<void> {
  return invoke("delete_model", { modelId });
}

export async function captureSupported(): Promise<boolean> {
  return invoke<boolean>("capture_supported");
}

export async function listAudioSources(): Promise<AudioSource[]> {
  return invoke<AudioSource[]>("list_audio_sources");
}

/** Pobiera plik audio lub wideo spod bezpośredniego adresu; zwraca ścieżkę w folderze nagrań. */
export async function downloadLink(url: string): Promise<string> {
  return invoke<string>("download_link", { url });
}

export async function cancelLinkDownload(): Promise<void> {
  return invoke("cancel_link_download");
}

/** Postęp `downloadLink`; `percent` null, gdy serwer nie podał rozmiaru. */
export type LinkProgress = { bytes: number; percent: number | null };

export type RecordingsInfo = { count: number; bytes: number };

export async function recordingsInfo(): Promise<RecordingsInfo> {
  return invoke<RecordingsInfo>("recordings_info");
}

export async function recordingsDelete(): Promise<void> {
  return invoke("recordings_delete");
}

export async function recordingsOpen(): Promise<void> {
  return invoke("recordings_open");
}

/**
 * Z `micId`: nagrywanie mieszane, `sourceId` to wtedy dźwięk systemowy.
 * Zwraca nazwę uratowanego pliku, jeśli poprzednie nagranie przerwała awaria.
 */
export async function startSystemCapture(sourceId?: string, micId?: string): Promise<string | null> {
  return invoke<string | null>("start_system_capture", { sourceId, micId });
}

/** Ratuje nagranie przerwane awarią; zwraca nazwę zachowanego pliku albo null. */
export async function rescueInterruptedRecording(): Promise<string | null> {
  return invoke<string | null>("rescue_interrupted_recording");
}

/** `fileStem`: nazwa pliku nagrania bez rozszerzenia (niepowtarzalna, np. z datą). */
export async function stopSystemCapture(fileStem?: string): Promise<string> {
  return invoke<string>("stop_system_capture", { fileStem });
}

export async function captureMixSupported(): Promise<boolean> {
  return invoke<boolean>("capture_mix_supported");
}

/** Jeden przepisany kawałek z napisów na żywo (zdarzenie `live-caption`). */
export interface LiveCaption {
  id: number;
  lang: string;
  text: string;
  audioMs: number;
  processMs: number;
}

/** Tłumaczenie kawałków `ids` (zdarzenie `live-translation`); tekst należy do ostatniego id. */
export interface LiveTranslation {
  ids: number[];
  text: string;
  processMs: number;
}

/** Tłumaczy inny model niż wybrany (zdarzenie `live-translation-fallback`); `ollamaOff`: bo Ollama nie odpowiada. */
export interface LiveFallback {
  wanted: string;
  used: string;
  ollamaOff: boolean;
  /** Wybrany model jest, ale nie zmieści się w pamięci obok Whispera. */
  lowMemory: boolean;
}

/** Czy ten system ma napisy na żywo (wersja testowa). */
export async function liveSupported(): Promise<boolean> {
  return invoke<boolean>("live_supported");
}

/** Startuje napisy na żywo dla trwającego nagrania. */
/** `translateTo`: kod języka tłumaczenia albo puste (bez tłumaczenia); `llmId`: model AI z ustawień; `device`, `llmDevice`: karta dla Whispera i dla modelu AI. */
export async function startLive(
  modelId: string | undefined,
  vocabulary?: string,
  translateTo?: string,
  llmId?: string,
  device?: string,
  llmDevice?: string
): Promise<void> {
  return invoke("start_live", { modelId, vocabulary, translateTo: translateTo || undefined, llmId, device, llmDevice });
}

/** Kończy napisy na żywo i czeka na zwolnienie modelu. */
export async function stopLive(): Promise<void> {
  return invoke("stop_live");
}

export async function getDiagnosticLogs(): Promise<string> {
  return invoke<string>("get_diagnostic_logs");
}

// --- Modele LLM i podsumowania AI (v0.3.0) ---

export type ModelKind = "whisper" | "llm";

export type SummaryMode = "summary" | "action_items" | "cleanup" | "question";

/** Najdłuższe własne pytanie do asystenta (jak MAX_QUESTION_CHARS w summarize.rs). */
export const MAX_QUESTION_CHARS = 500;

/** Pytanie i odpowiedź z rozmowy o nagraniu. */
export type Exchange = { question: string; answer: string };

export type LlmBackendStatus = {
  ollama_running: boolean;
  ollama_model: string | null;
  sidecar_model_ready: boolean;
  sidecar_model_name: string | null;
  /** Backend, który zostanie użyty: wybór użytkownika, a bez niego Ollama przed llama.cpp. */
  active_backend: "ollama" | "llama.cpp" | null;
};

/**
 * Czytelna nazwa modelu z Ollamy, np.
 * "SpeakLeash/bielik-11b-v3.0-instruct:Q4_K_M" → "Bielik 11B v3.0 (Q4_K_M)",
 * "qwen2.5:7b" → "Qwen2.5 7B".
 */
export function formatOllamaModelName(raw: string): string {
  const withoutNs = raw.includes("/") ? raw.slice(raw.lastIndexOf("/") + 1) : raw;
  const [base, tag] = withoutNs.split(":");
  const words = base
    .split(/[-_]/)
    .filter((w) => w && !/^(instruct|chat|it)$/i.test(w))
    .map((w) => {
      if (/^\d+(\.\d+)?[bm]$/i.test(w)) return w.toUpperCase();
      if (/^v\d/i.test(w)) return w.toLowerCase();
      return w.charAt(0).toUpperCase() + w.slice(1);
    });
  const name = words.join(" ");
  if (!tag || tag === "latest") return name;
  if (/^\d+(\.\d+)?[bm]$/i.test(tag)) return `${name} ${tag.toUpperCase()}`;
  return `${name} (${tag})`;
}

/** Nazwa modelu AI, który faktycznie zostanie użyty, albo null. */
export function activeLlmLabel(status: LlmBackendStatus | null): { model: string; backend: string } | null {
  if (!status || !status.active_backend) return null;
  if (status.active_backend === "ollama") {
    return { model: formatOllamaModelName(status.ollama_model ?? "?"), backend: "Ollama" };
  }
  return { model: status.sidecar_model_name ?? "GGUF", backend: "llama.cpp" };
}

export type SummaryChunkPayload = {
  /** Identyfikator uruchomienia (z `summarizeTranscript`) — odrzucamy stare. */
  run_id: number;
  chunk: string;
  done: boolean;
  backend: string;
};

export type SummaryProgressPayload = {
  run_id: number;
  phase: "chunk" | "combine";
  step: number;
  total: number;
};

/** Pliki modelu Parakeet, pobierane razem. */
export async function listParakeetModels(): Promise<WhisperModelInfo[]> {
  return invoke<WhisperModelInfo[]>("list_parakeet_models");
}

/** Modele rozpoznawania mówców (segmentacja + głos), pobierane razem. */
export async function listDiarizationModels(): Promise<WhisperModelInfo[]> {
  return invoke<WhisperModelInfo[]>("list_diarization_models");
}

export async function listLlmModels(): Promise<WhisperModelInfo[]> {
  return invoke<WhisperModelInfo[]>("list_llm_models");
}

/** `language`: język tekstu dla asystenta; od niego zależy model zapasowy. */
export async function checkLlmBackend(language: string, preferredLlmId?: string): Promise<LlmBackendStatus> {
  return invoke<LlmBackendStatus>("check_llm_backend", { language, preferredLlmId });
}

export async function summarizeTranscript(
  runId: number,
  text: string,
  mode: SummaryMode,
  language: string,
  preferredLlmId?: string,
  device?: string,
  /** Tylko tryb „question”: pytanie użytkownika. */
  question?: string,
  /** Tylko tryb „question”: wcześniejsze wymiany tej rozmowy. */
  history?: Exchange[]
): Promise<SummaryResult> {
  return invoke<SummaryResult>("summarize_transcript", { runId, text, mode, language, preferredLlmId, device, question, history });
}

/** Wynik asystenta; `preview`: wersja darmowa przetworzyła tylko początek tekstu. */
export interface SummaryResult {
  text: string;
  /** Model, który odpowiedział. */
  model: string;
  preview: boolean;
  /** Tylko „Redakcja”: długość wyniku w % oryginału, gdy model wyraźnie skrócił (< 100) albo wydłużył (> 100) tekst. */
  cleanup_percent: number | null;
}

export async function cancelSummary(): Promise<void> {
  return invoke("cancel_summary");
}

/** Stan Pro: licencja, czy limity wersji darmowej działają i ile pełnych użyć zostało. */
export interface ProStatus {
  pro: boolean;
  limits: boolean;
  diarize_left: number;
  summarize_left: number;
}

export async function getProStatus(): Promise<ProStatus> {
  return invoke<ProStatus>("pro_status");
}

/** Cennik na silowhisper.com w języku interfejsu (strona nie ma wersji niemieckiej: DE → EN). */
export function pricingUrl(lang: "pl" | "en" | "de"): string {
  return lang === "pl" ? "https://silowhisper.com/pl/pricing/" : "https://silowhisper.com/pricing/";
}
