import { useEffect, useMemo, useRef, useState } from "react";
import "./App.css";
import { BetaBanner } from "./components/BetaBanner";
import { UpdateBanner } from "./components/UpdateBanner";
import { LicensePanel } from "./components/LicensePanel";
import { ProUpsell, usesLabel } from "./components/ProUpsell";
import { DropZone } from "./components/DropZone";
import { ProgressBar } from "./components/ProgressBar";
import { TranscriptionView } from "./components/TranscriptionView";
import { ExportButtons } from "./components/ExportButtons";
import { SetupWizard } from "./components/SetupWizard";
import { formatGb } from "./components/ModelFit";
import { SettingsPanel } from "./components/SettingsPanel";
import { HistoryPanel } from "./components/HistoryPanel";
import { QueueList, QueueItem } from "./components/QueueList";
import { TesterTools } from "./components/TesterTools";
import { AiSummaryPanel } from "./components/AiSummaryPanel";
import { LiveCaptions } from "./components/LiveCaptions";
import {
  transcribeFile,
  appleSpeechAvailable,
  APPLE_LANGUAGES,
  type ComputeDevice,
  type Engine,
  checkDeviceMemory,
  type LowMemory,
  listComputeDevices,
  cancelTranscription,
  exportTxt,
  exportSrt,
  exportVtt,
  exportPdf,
  exportDocx,
  historyAdd,
  historyGet,
  expandMediaPaths,
  listModels,
  listDiarizationModels,
  licenseStatus,
  getProStatus,
  type ProStatus,
  LicenseInfo,
  downloadModel,
  captureSupported,
  captureMixSupported,
  listAudioSources,
  startSystemCapture,
  stopSystemCapture,
  liveSupported,
  startLive,
  stopLive,
  LiveCaption,
  LiveFallback,
  LiveTranslation,
  checkLlmBackend,
  activeLlmLabel,
  AudioSource,
  LlmBackendStatus,
  TranscriptSegment,
  WhisperModelInfo,
} from "./lib/tauri";
import { buildSpeakerText, speakerIds, trackSpeakers } from "./lib/speakers";
import { listen } from "@tauri-apps/api/event";
import { useLanguage } from "./LanguageContext";

type Status = "idle" | "transcribing" | "done" | "error" | "cancelled";
type ProgressPayload = { percent: number };

const ACTIVE_MODEL_STORAGE_KEY = "ai-transkrypt.active-model";
const ACTIVE_LLM_STORAGE_KEY = "ai-transkrypt.active-llm-model";
/** Ekran wyboru modeli z wymaganiami pamięci — raz, także po aktualizacji z ≤ v0.3.0. */
const SETUP_DONE_STORAGE_KEY = "ai-transkrypt.setup-done";
// Pierwsza transkrypcja na karcie trwa dłużej: sterownik przygotowuje shadery i zapamiętuje je na później.
const FIRST_TRANSCRIPTION_DONE_KEY = "ai-transkrypt.first-transcription-done";
const VOCABULARY_STORAGE_KEY = "ai-transkrypt.vocabulary";
const HISTORY_ENABLED_STORAGE_KEY = "ai-transkrypt.history-enabled";
const VAD_ENABLED_STORAGE_KEY = "ai-transkrypt.vad-enabled";
const LIVE_ENABLED_STORAGE_KEY = "ai-transkrypt.live-enabled";
const LIVE_TRANSLATE_STORAGE_KEY = "ai-transkrypt.live-translate-to";
const DIARIZE_ENABLED_STORAGE_KEY = "ai-transkrypt.diarize-enabled";
/** Silnik rozpoznawania mowy wybrany przez użytkownika ("whisper" albo "apple"). */
const ENGINE_STORAGE_KEY = "ai-transkrypt.engine";
/** Karta graficzna albo procesor ("" = automatycznie), osobno dla Whispera i modelu AI. */
const WHISPER_DEVICE_STORAGE_KEY = "ai-transkrypt.whisper-device";
const LLM_DEVICE_STORAGE_KEY = "ai-transkrypt.llm-device";

function readStored(key: string): string {
  try {
    return localStorage.getItem(key) || "";
  } catch {
    return "";
  }
}

export default function App() {
  const { t, lang } = useLanguage();

  const [queue, setQueue] = useState<QueueItem[]>([]);
  /** Pozycja kolejki, której transkrypcja jest na ekranie. */
  const [selectedId, setSelectedId] = useState<number | null>(null);
  /** Który plik kolejki jest teraz transkrybowany (do etykiety paska postępu). */
  const [queuePos, setQueuePos] = useState<{ n: number; total: number } | null>(null);
  const nextQueueId = useRef(1);
  const [status, setStatus] = useState<Status>("idle");
  const [progress, setProgress] = useState(0);
  const [text, setText] = useState("");
  const [segments, setSegments] = useState<TranscriptSegment[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [language, setLanguage] = useState<string>(() => (lang === "en" ? "" : lang));
  const [vocabulary, setVocabulary] = useState<string>(() => {
    try {
      return localStorage.getItem(VOCABULARY_STORAGE_KEY) || "";
    } catch {
      return "";
    }
  });
  const [historyEnabled, setHistoryEnabled] = useState<boolean>(() => {
    try {
      return localStorage.getItem(HISTORY_ENABLED_STORAGE_KEY) !== "0";
    } catch {
      return true;
    }
  });
  const [showHistory, setShowHistory] = useState(false);
  /** Wycinanie ciszy przed transkrypcją (Silero VAD), domyślnie włączone. */
  const [vadEnabled, setVadEnabled] = useState<boolean>(() => {
    try {
      return localStorage.getItem(VAD_ENABLED_STORAGE_KEY) !== "0";
    } catch {
      return true;
    }
  });
  /** Rozpoznawanie mówców (diaryzacja), domyślnie wyłączone. Modele pobierane przy pierwszym włączeniu. */
  const [diarizeEnabled, setDiarizeEnabled] = useState<boolean>(() => {
    try {
      return localStorage.getItem(DIARIZE_ENABLED_STORAGE_KEY) === "1";
    } catch {
      return false;
    }
  });
  /** Podana liczba mówców ("" = automatycznie). */
  const [numSpeakers, setNumSpeakers] = useState("");
  /** Postęp pobierania modeli diaryzacji (null = nie trwa). */
  const [diarizeDownload, setDiarizeDownload] = useState<number | null>(null);
  /** Etap pracy: transkrypcja albo rozpoznawanie mówców (do etykiety paska postępu). */
  const [stage, setStage] = useState<"transcribe" | "diarize">("transcribe");
  /** Licencja Pro (null = wersja darmowa). */
  const [license, setLicense] = useState<LicenseInfo | null>(null);
  const [showLicense, setShowLicense] = useState(false);
  const [proStatus, setProStatus] = useState<ProStatus | null>(null);
  const refreshProStatus = () => {
    getProStatus()
      .then(setProStatus)
      .catch(() => {});
  };
  /** Wersja darmowa: mówcy rozpoznani tylko do tej chwili (ms) w bieżącym wyniku. */
  const [speakersLimitMs, setSpeakersLimitMs] = useState<number | null>(null);
  /** Nazwy mówców nadane przez użytkownika (klucz: numer mówcy). */
  const [speakerNames, setSpeakerNames] = useState<Record<number, string>>({});
  /** Nazwa pliku wpisu otwartego z historii (gdy nie ma wybranego pliku). */
  const [historyName, setHistoryName] = useState<string | null>(null);
  /** Zmienia się przy otwarciu wpisu z historii: panel AI startuje wtedy od zera. */
  const [viewKey, setViewKey] = useState(0);
  const [isRecording, setIsRecording] = useState(false);
  const [canRecord, setCanRecord] = useState(true);
  /** Napisy na żywo (wersja testowa): czy system je ma, czy włączone, tekst bieżącego nagrania. */
  const [canLive, setCanLive] = useState(false);
  const [liveEnabled, setLiveEnabled] = useState<boolean>(() => {
    try {
      return localStorage.getItem(LIVE_ENABLED_STORAGE_KEY) === "1";
    } catch {
      return false;
    }
  });
  const [liveCaptions, setLiveCaptions] = useState<LiveCaption[]>([]);
  const [liveError, setLiveError] = useState<string | null>(null);
  const [liveActive, setLiveActive] = useState(false);
  /** Tłumaczenie napisów na żywo modelem AI: kod języka albo puste (wył.). */
  const [liveTranslateTo, setLiveTranslateTo] = useState<string>(() => {
    try {
      return localStorage.getItem(LIVE_TRANSLATE_STORAGE_KEY) || "";
    } catch {
      return "";
    }
  });
  const [liveTranslations, setLiveTranslations] = useState<LiveTranslation[]>([]);
  const [liveTranslationError, setLiveTranslationError] = useState<string | null>(null);
  const [liveFallback, setLiveFallback] = useState<LiveFallback | null>(null);
  const [liveLoadingModel, setLiveLoadingModel] = useState("");
  /** Język tłumaczenia bieżącego nagrania (zmiana wyboru w trakcie nie myli panelu). */
  const [liveSessionTranslateTo, setLiveSessionTranslateTo] = useState("");

  const [audioSources, setAudioSources] = useState<AudioSource[]>([]);
  const [selectedSourceId, setSelectedSourceId] = useState<string>("default-system");
  /** Nagrywanie mieszane (opcja „mix”): osobno wybrany dźwięk systemowy i mikrofon. */
  const [mixSupported, setMixSupported] = useState(false);
  const [mixSystemId, setMixSystemId] = useState<string>("default-system");
  const [mixMicId, setMixMicId] = useState<string>("default-mic");
  const [isStartingCapture, setIsStartingCapture] = useState(false);

  const [models, setModels] = useState<WhisperModelInfo[]>([]);
  const [activeModelId, setActiveModelId] = useState<string>(() => {
    try {
      return localStorage.getItem(ACTIVE_MODEL_STORAGE_KEY) || "small";
    } catch {
      return "small";
    }
  });
  const [modelReady, setModelReady] = useState<boolean | null>(null);
  const [showSettings, setShowSettings] = useState(false);
  const [devices, setDevices] = useState<ComputeDevice[]>([]);
  const [whisperDevice, setWhisperDevice] = useState(() => readStored(WHISPER_DEVICE_STORAGE_KEY));
  const [llmDevice, setLlmDevice] = useState(() => readStored(LLM_DEVICE_STORAGE_KEY));
  /** Zapisanej karty nie ma w komputerze: wróciliśmy do „Automatycznie”. */
  const [deviceLost, setDeviceLost] = useState(false);

  function chooseDevice(key: string, set: (id: string) => void, id: string) {
    set(id);
    setDeviceLost(false);
    try {
      localStorage.setItem(key, id);
    } catch {
      // brak localStorage: wybór działa do zamknięcia aplikacji
    }
  }
  const chooseWhisperDevice = (id: string) => chooseDevice(WHISPER_DEVICE_STORAGE_KEY, setWhisperDevice, id);
  const chooseLlmDevice = (id: string) => chooseDevice(LLM_DEVICE_STORAGE_KEY, setLlmDevice, id);

  useEffect(() => {
    listComputeDevices()
      .then((list) => {
        setDevices(list);
        const missing = (id: string) => id !== "" && id !== "cpu" && !list.some((d) => d.id === id);
        const lost = missing(whisperDevice) || missing(llmDevice);
        if (missing(whisperDevice)) chooseWhisperDevice("");
        if (missing(llmDevice)) chooseLlmDevice("");
        setDeviceLost(lost);
      })
      .catch(() => {});
  }, []);
  const [firstTranscriptionDone, setFirstTranscriptionDone] = useState<boolean>(() => {
    try {
      return localStorage.getItem(FIRST_TRANSCRIPTION_DONE_KEY) === "1";
    } catch {
      return false;
    }
  });
  const [engine, setEngine] = useState<Engine>(() => {
    try {
      return localStorage.getItem(ENGINE_STORAGE_KEY) === "apple" ? "apple" : "whisper";
    } catch {
      return "whisper";
    }
  });
  /** Czy działa silnik macOS (null = jeszcze sprawdzamy). */
  const [appleAvailable, setAppleAvailable] = useState<boolean | null>(null);
  useEffect(() => {
    appleSpeechAvailable().then(setAppleAvailable);
  }, []);
  function chooseEngine(next: Engine) {
    setEngine(next);
    try {
      localStorage.setItem(ENGINE_STORAGE_KEY, next);
    } catch {
      // ignore storage errors
    }
  }
  /** Silnik macOS faktycznie w użyciu: wybrany, działa i język to EN/DE. */
  const appleChosen = engine === "apple" && appleAvailable === true;
  const appleInUse = appleChosen && APPLE_LANGUAGES.includes(language);
  const [setupDone, setSetupDone] = useState<boolean>(() => {
    try {
      return localStorage.getItem(SETUP_DONE_STORAGE_KEY) === "1";
    } catch {
      return false;
    }
  });

  const [llmBackend, setLlmBackend] = useState<LlmBackendStatus | null>(null);
  const [activeLlmId, setActiveLlmId] = useState<string | undefined>(() => {
    try {
      return localStorage.getItem(ACTIVE_LLM_STORAGE_KEY) || undefined;
    } catch {
      return undefined;
    }
  });

  /** Wybrany model nie mieści się na wybranej karcie: ostrzeżenie, a napisy na żywo nie startują. */
  const [lowMemory, setLowMemory] = useState<LowMemory | null>(null);
  useEffect(() => {
    let alive = true;
    checkDeviceMemory(activeModelId, whisperDevice)
      .catch(() => null)
      .then((r) => {
        if (alive) setLowMemory(r);
      });
    return () => {
      alive = false;
    };
  }, [activeModelId, whisperDevice, models]);
  function lowMemoryText(low: LowMemory): string {
    return t("deviceLowMemory")
      .replace("{device}", low.device)
      .replace("{have}", formatGb(low.device_gb))
      .replace("{need}", formatGb(low.needed_gb));
  }

  const currentTaskId = useRef<number>(0);

  const isBusy = status === "transcribing";

  function selectModel(id: string) {
    setActiveModelId(id);
    try {
      localStorage.setItem(ACTIVE_MODEL_STORAGE_KEY, id);
    } catch {
      // ignore storage errors
    }
  }

  async function refreshLlmBackend(llmId = activeLlmId) {
    try {
      setLlmBackend(await checkLlmBackend(llmId));
    } catch {
      setLlmBackend({
        ollama_running: false,
        ollama_model: null,
        sidecar_model_ready: false,
        sidecar_model_name: null,
        active_backend: null,
      });
    }
  }

  function selectLlm(id: string) {
    setActiveLlmId(id);
    try {
      localStorage.setItem(ACTIVE_LLM_STORAGE_KEY, id);
    } catch {
      // ignore storage errors
    }
    refreshLlmBackend(id);
  }

  async function refreshModels() {
    try {
      const list = await listModels();
      setModels(list);
      const installed = list.filter((m) => m.installed);
      if (installed.length === 0) {
        setModelReady(false);
        return;
      }
      setModelReady(true);
      if (!installed.some((m) => m.id === activeModelId)) {
        selectModel(installed[0].id);
      }
    } catch {
      setModelReady(false);
    }
  }

  useEffect(() => {
    refreshModels();
    refreshLlmBackend();
    captureSupported()
    .then(setCanRecord)
    .catch(() => {});
    liveSupported()
    .then(setCanLive)
    .catch(() => {});
    captureMixSupported()
    .then(setMixSupported)
    .catch(() => {});
    listAudioSources()
    .then(setAudioSources)
    .catch(() => {});
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    listen<ProgressPayload>("transcription-progress", (event) => {
      if (isBusy) setProgress(event.payload.percent);
    }).then((fn) => {
      unlisten = fn;
    });
    let unlistenDiar: (() => void) | undefined;
    listen<ProgressPayload>("diarization-progress", (event) => {
      if (!isBusy) return;
      setStage("diarize");
      setProgress(event.payload.percent);
    }).then((fn) => {
      unlistenDiar = fn;
    });
    return () => {
      if (unlisten) unlisten();
      if (unlistenDiar) unlistenDiar();
    };
  }, [isBusy]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    listen<{ model_id: string; percent: number }>("model-download-progress", (event) => {
      if (event.payload.model_id.startsWith("diar-")) setDiarizeDownload(event.payload.percent);
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  // Nowy wynik (transkrypcja, kolejka, historia): nazwy mówców od nowa.
  useEffect(() => {
    setSpeakerNames({});
  }, [segments]);

  useEffect(() => {
    licenseStatus()
      .then(setLicense)
      .catch(() => {});
  }, []);

  // Stan Pro zależy od licencji, więc odświeżamy go po każdej jej zmianie.
  useEffect(refreshProStatus, [license]);

  const speakers = useMemo(() => speakerIds(segments), [segments]);
  const tracks = useMemo(() => trackSpeakers(segments), [segments]);
  function defaultSpeakerName(id: number): string {
    if (id === tracks.me) return t("speakerMe");
    if (id === tracks.system) return t("speakerSystem");
    return t("speakerDefault").replace("{n}", String(id + 1));
  }
  function speakerName(id: number): string {
    return speakerNames[id]?.trim() || defaultSpeakerName(id);
  }
  /** Tekst do widoku, eksportów TXT/PDF/DOCX i podsumowania AI: z etykietami mówców, gdy są. */
  const displayText = speakers.length > 0 ? buildSpeakerText(segments, speakerName) : text;
  /** Nazwy dla napisów SRT/VTT (indeks = numer mówcy). */
  function speakerNameList(): string[] {
    const max = speakers.length > 0 ? speakers[speakers.length - 1] : -1;
    return Array.from({ length: max + 1 }, (_, id) => speakerName(id));
  }

  async function handleStartCapture() {
    setError(null);
    setIsStartingCapture(true);
    try {
      if (selectedSourceId === "mix") {
        await startSystemCapture(mixSystemId, mixMicId);
      } else {
        await startSystemCapture(selectedSourceId);
      }
      setIsRecording(true);
      setLiveCaptions([]);
      setLiveError(null);
      setLiveTranslations([]);
      setLiveTranslationError(null);
      setLiveFallback(null);
      setLiveLoadingModel("");
      setLiveActive(false);
      if (canLive && liveEnabled) {
        // Błąd napisów nie przerywa nagrywania: pokazujemy go w panelu.
        setLiveActive(true);
        setLiveSessionTranslateTo(liveTranslateTo);
        // Brak pamięci karty zamknąłby cały program razem z nagraniem.
        const low = await checkDeviceMemory(activeModelId, whisperDevice).catch(() => null);
        if (low) {
          setLiveError(lowMemoryText(low));
          return;
        }
        startLive(activeModelId, vocabulary, liveTranslateTo, activeLlmId, whisperDevice, llmDevice).catch((e: any) =>
          setLiveError(e?.message ?? String(e))
        );
      }
    } catch (e: any) {
      setError(e?.message ?? String(e));
    } finally {
      setIsStartingCapture(false);
    }
  }

  /** Niepowtarzalna nazwa nagrania z lokalną datą i godziną, np. nagranie-2026-12-11_14-05-09. */
  function recordingStem(): string {
    const d = new Date();
    const p = (n: number) => String(n).padStart(2, "0");
    return `${t("recordingPrefix")}-${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}_${p(d.getHours())}-${p(d.getMinutes())}-${p(d.getSeconds())}`;
  }

  async function handleStopCapture() {
    // Najpierw napisy na żywo: zwalniają model przed pełną transkrypcją.
    await stopLive().catch(() => {});
    setLiveActive(false);
    try {
      const wavPath = await stopSystemCapture(recordingStem());
      setIsRecording(false);

      if (wavPath) {
        addToQueue([wavPath]);
      }
    } catch (e: any) {
      setIsRecording(false);
      setError(e?.message ?? String(e));
    }
  }

  const selectedItem = queue.find((i) => i.id === selectedId) ?? null;

  function fileName(path: string): string {
    return path.split(/[\\/]/).pop() || path;
  }

  /** Dopisuje pliki na koniec kolejki; pomija te, które już w niej są. */
  function addToQueue(paths: string[]) {
    setError(null);
    setQueue((q) => {
      const known = new Set(q.map((i) => i.path));
      const added: QueueItem[] = [];
      for (const path of paths) {
        if (known.has(path)) continue;
        known.add(path);
        added.push({ id: nextQueueId.current++, path, name: fileName(path), status: "waiting" });
      }
      return added.length ? [...q, ...added] : q;
    });
    if (status === "cancelled" || status === "error") setStatus("idle");
  }

  /** Upuszczone lub wybrane pliki i foldery -> pliki audio/wideo w kolejce. */
  async function handlePaths(paths: string[]) {
    try {
      const files = await expandMediaPaths(paths);
      if (files.length === 0) {
        setError(t("queueNothingFound"));
        return;
      }
      addToQueue(files);
    } catch (e: any) {
      setError(e?.message ?? String(e));
    }
  }

  function patchQueueItem(id: number, patch: Partial<QueueItem>) {
    setQueue((q) => q.map((i) => (i.id === id ? { ...i, ...patch } : i)));
  }

  function showQueueItem(id: number) {
    const item = queue.find((i) => i.id === id);
    if (!item || item.status !== "done") return;
    setSelectedId(id);
    setHistoryName(null);
    setViewKey((k) => k + 1);
    setText(item.text ?? "");
    setSegments(item.segments ?? []);
    setSpeakersLimitMs(null);
    setStatus("done");
    setError(null);
  }

  function removeQueueItem(id: number) {
    setQueue((q) => q.filter((i) => i.id !== id));
    if (id === selectedId) {
      setSelectedId(null);
      setText("");
      setSegments([]);
      setSpeakersLimitMs(null);
      setStatus("idle");
    }
  }

  function clearAll() {
    setQueue([]);
    setSelectedId(null);
    setHistoryName(null);
    setText("");
    setSegments([]);
    setSpeakersLimitMs(null);
    setStatus("idle");
    setProgress(0);
    setError(null);
    currentTaskId.current++;
  }

  function exportBaseName(): string {
    const name = selectedItem?.name ?? historyName ?? "";
    return name.replace(/\.[^.]+$/, "") || "transcription";
  }

  function updateHistoryEnabled(value: boolean) {
    setHistoryEnabled(value);
    try {
      localStorage.setItem(HISTORY_ENABLED_STORAGE_KEY, value ? "1" : "0");
    } catch {
      // brak localStorage: ustawienie działa do zamknięcia aplikacji
    }
  }

  async function openHistoryEntry(id: number) {
    try {
      const entry = await historyGet(id);
      currentTaskId.current++;
      setSelectedId(null);
      setHistoryName(entry.file_name);
      setViewKey((k) => k + 1);
      setText(entry.text);
      setSegments(entry.segments);
      setSpeakersLimitMs(null);
      setProgress(0);
      setError(null);
      setStatus("done");
      setShowHistory(false);
    } catch (e: any) {
      setError(e?.message ?? String(e));
      setShowHistory(false);
    }
  }

  function toggleLive() {
    const value = !liveEnabled;
    setLiveEnabled(value);
    try {
      localStorage.setItem(LIVE_ENABLED_STORAGE_KEY, value ? "1" : "0");
    } catch {
      // brak localStorage: ustawienie działa do zamknięcia aplikacji
    }
  }

  function changeLiveTranslate(value: string) {
    setLiveTranslateTo(value);
    try {
      localStorage.setItem(LIVE_TRANSLATE_STORAGE_KEY, value);
    } catch {
      // brak localStorage: ustawienie działa do zamknięcia aplikacji
    }
  }

  // Zdarzenia napisów na żywo z wątku w Ruście.
  useEffect(() => {
    let unCaption: (() => void) | undefined;
    let unError: (() => void) | undefined;
    let unTr: (() => void) | undefined;
    let unTrError: (() => void) | undefined;
    let unFallback: (() => void) | undefined;
    let unLoading: (() => void) | undefined;
    listen<LiveTranslation>("live-translation", (event) => {
      setLiveTranslations((tr) => [...tr, event.payload]);
    }).then((fn) => {
      unTr = fn;
    });
    listen<string>("live-translation-error", (event) => {
      setLiveTranslationError(event.payload);
    }).then((fn) => {
      unTrError = fn;
    });
    listen<LiveFallback>("live-translation-fallback", (event) => {
      setLiveFallback(event.payload);
    }).then((fn) => {
      unFallback = fn;
    });
    listen<string>("live-translation-loading", (event) => {
      setLiveLoadingModel(event.payload);
    }).then((fn) => {
      unLoading = fn;
    });
    listen<LiveCaption>("live-caption", (event) => {
      setLiveCaptions((c) => [...c, event.payload]);
    }).then((fn) => {
      unCaption = fn;
    });
    listen<string>("live-error", (event) => {
      setLiveError(event.payload);
    }).then((fn) => {
      unError = fn;
    });
    return () => {
      if (unCaption) unCaption();
      if (unError) unError();
      if (unTr) unTr();
      if (unTrError) unTrError();
      if (unFallback) unFallback();
      if (unLoading) unLoading();
    };
  }, []);

  function toggleVad() {
    const value = !vadEnabled;
    setVadEnabled(value);
    try {
      localStorage.setItem(VAD_ENABLED_STORAGE_KEY, value ? "1" : "0");
    } catch {
      // brak localStorage: ustawienie działa do zamknięcia aplikacji
    }
  }

  async function toggleDiarize() {
    const value = !diarizeEnabled;
    if (value) {
      setError(null);
      try {
        // Modele pobieramy przy pierwszym włączeniu (razem ~45 MB).
        const missing = (await listDiarizationModels()).filter((m) => !m.installed);
        for (const m of missing) {
          setDiarizeDownload(0);
          await downloadModel(m.id);
        }
      } catch (e: any) {
        setError(e?.message ?? String(e));
        return;
      } finally {
        setDiarizeDownload(null);
      }
    }
    setDiarizeEnabled(value);
    try {
      localStorage.setItem(DIARIZE_ENABLED_STORAGE_KEY, value ? "1" : "0");
    } catch {
      // brak localStorage: ustawienie działa do zamknięcia aplikacji
    }
  }

  function updateVocabulary(value: string) {
    setVocabulary(value);
    try {
      localStorage.setItem(VOCABULARY_STORAGE_KEY, value);
    } catch {
      // brak localStorage: słownik działa do zamknięcia aplikacji
    }
  }

  /** Pliki do zrobienia: czekające, przerwane i z błędem. Gdy brak, ponownie wybrany plik. */
  function pendingItems(): QueueItem[] {
    const pending = queue.filter((i) => i.status !== "done" && i.status !== "running");
    if (pending.length > 0) return pending;
    return selectedItem ? [selectedItem] : [];
  }

  async function handleTranscribe() {
    const pending = pendingItems();
    if (pending.length === 0) return;

    const taskId = ++currentTaskId.current;

    setStatus("transcribing");
    setProgress(0);
    setText("");
    setSegments([]);
    setSpeakersLimitMs(null);
    setSelectedId(null);
    setHistoryName(null);
    setError(null);

    let anyDone = false;
    let lastError: string | null = null;

    const speakersCount = parseInt(numSpeakers, 10);
    for (let n = 0; n < pending.length; n++) {
      const item = pending[n];
      setQueuePos({ n: n + 1, total: pending.length });
      setProgress(0);
      setStage("transcribe");
      patchQueueItem(item.id, { status: "running", error: undefined });

      try {
        if (appleChosen && !appleInUse && !modelReady) {
          throw new Error(t(language === "" ? "engineAppleAutoNeedsWhisper" : "engineAppleNeedsWhisper"));
        }
        const result = await transcribeFile(
          item.path,
          language,
          activeModelId,
          vocabulary,
          vadEnabled,
          diarizeEnabled,
          speakersCount > 0 ? speakersCount : undefined,
          appleInUse ? "apple" : "whisper",
          whisperDevice
        );
        // Anulowanie albo wyczyszczenie kolejki: handleCancel / clearAll już zaktualizowały stan.
        if (currentTaskId.current !== taskId) return;

        patchQueueItem(item.id, { status: "done", text: result.text, segments: result.segments });
        anyDone = true;
        setProgress(100);
        setSelectedId(item.id);
        setViewKey((k) => k + 1);
        setText(result.text);
        setSegments(result.segments);
        setSpeakersLimitMs(result.speakers_limit_ms ?? null);
        refreshProStatus();
        if (historyEnabled && result.text.trim()) {
          historyAdd({
            file_name: item.name,
            language: language || "auto",
            model_id: activeModelId,
            text: result.text,
            segments: result.segments,
          }).catch((e: any) => {
            // Błąd zapisu historii nie psuje transkrypcji: tylko komunikat.
            setError(`${t("historySaveError")}: ${e?.message ?? String(e)}`);
          });
        }
        if (!firstTranscriptionDone) {
          setFirstTranscriptionDone(true);
          try {
            localStorage.setItem(FIRST_TRANSCRIPTION_DONE_KEY, "1");
          } catch {
            // brak localStorage: komunikat pokaże się ponownie, to nieszkodliwe
          }
        }
      } catch (e: any) {
        if (currentTaskId.current !== taskId) return;
        lastError = e?.message ?? String(e);
        // Błąd jednego pliku nie zatrzymuje kolejki.
        patchQueueItem(item.id, { status: "error", error: lastError ?? undefined });
      }
    }

    setQueuePos(null);
    if (anyDone) {
      setStatus("done");
    } else {
      setStatus("error");
      setError(lastError);
    }
  }

  async function handleCancel() {
    currentTaskId.current++;
    // Przerwany plik i wszystkie dalsze zostają w kolejce; „Transkrybuj” wznawia.
    setQueue((q) => q.map((i) => (i.status === "running" ? { ...i, status: "cancelled" } : i)));
    setQueuePos(null);
    setStatus("cancelled");
    setProgress(0);
    try {
      await cancelTranscription();
    } catch (e) {
      console.error("Błąd anulowania:", e);
    }
  }

  async function handleExportTxt() {
    try {
      const baseName = exportBaseName();
      await exportTxt(displayText, `${baseName}.txt`);
    } catch (e: any) {
      setError(e?.message ?? String(e));
    }
  }

  async function handleExportSrt() {
    try {
      const baseName = exportBaseName();
      await exportSrt(segments, `${baseName}.srt`, speakerNameList());
    } catch (e: any) {
      setError(e?.message ?? String(e));
    }
  }

  async function handleExportVtt() {
    try {
      const baseName = exportBaseName();
      await exportVtt(segments, `${baseName}.vtt`, speakerNameList());
    } catch (e: any) {
      setError(e?.message ?? String(e));
    }
  }

  async function handleExportPdf() {
    try {
      const baseName = exportBaseName();
      await exportPdf(displayText, `${baseName}.pdf`);
    } catch (e: any) {
      setError(e?.message ?? String(e));
    }
  }

  async function handleExportDocx() {
    try {
      const baseName = exportBaseName();
      await exportDocx(displayText, `${baseName}.docx`);
    } catch (e: any) {
      setError(e?.message ?? String(e));
    }
  }

  if (modelReady === null || appleAvailable === null) {
    return <div style={{ padding: 32 }}>{t("modelChecking")}</div>;
  }

  // Bez modelu Whisper można pracować tylko z wybranym silnikiem macOS.
  if ((!modelReady && !appleChosen) || !setupDone) {
    return (
      <SetupWizard
      appleAvailable={appleAvailable}
      onFinish={(whisperId, llmId, chosenEngine) => {
        chooseEngine(chosenEngine);
        if (whisperId) selectModel(whisperId);
        if (llmId) selectLlm(llmId);
        try {
          localStorage.setItem(SETUP_DONE_STORAGE_KEY, "1");
        } catch {
          // ignore storage errors
        }
        setSetupDone(true);
        refreshModels();
      }}
      />
    );
  }

  const installedModels = models.filter((m) => m.installed);
  const activeWhisperName =
    installedModels.find((m) => m.id === activeModelId)?.name ?? installedModels[0]?.name ?? "—";
  const activeLlm = activeLlmLabel(llmBackend);

  return (
    <div className="app">
    <header className="app__header">
    <div>
    <h1 className="app__title">{t("appTitle")}</h1>
    <div className="app__subtitle">{t("appSubtitle")}</div>
    <div className="model-bar">
    <span className="model-chip" title={t("headerTranscription")}>
    🎙 {t("headerTranscription")}: <strong>{appleInUse ? t("engineApple") : activeWhisperName}</strong>
    </span>
    <span
    className={`model-chip${activeLlm ? "" : " model-chip--off"}`}
    title={llmBackend?.ollama_model ?? llmBackend?.sidecar_model_name ?? ""}
    >
    ✨ {t("headerAnalysis")}:{" "}
    {activeLlm ? (
      <>
      <strong>{activeLlm.model}</strong> · {activeLlm.backend}
      </>
    ) : llmBackend === null ? (
      "…"
    ) : (
      t("headerNoAi")
    )}
    </span>
    </div>
    </div>
    <div className="app__header-actions">
    <button
    className="btn"
    disabled={isBusy || isRecording}
    onClick={() => setShowHistory(true)}
    >
    {t("historyButton")}
    </button>
    <button
    className="btn"
    disabled={isBusy || isRecording}
    onClick={() => setShowSettings(true)}
    >
    {t("settingsButton")}
    </button>
    <button
    className="btn"
    disabled={isBusy || isRecording}
    onClick={() => setShowLicense(true)}
    >
    {license ? t("licenseButtonPro") : t("licenseButton")}
    </button>
    {proStatus?.limits && !proStatus.pro && (
      <button
      className="free-badge"
      title={t("freeBadgeHint")}
      onClick={() => setShowLicense(true)}
      disabled={isBusy || isRecording}
      >
      ⭐ {t("freeBadgeTitle")}
      <span className="free-badge__item">
      {t("freeBadgeSpeakers")}: <strong>{usesLabel(t, proStatus.diarize_left)}</strong>
      </span>
      <span className="free-badge__item">
      {t("freeBadgeAssistant")}: <strong>{usesLabel(t, proStatus.summarize_left)}</strong>
      </span>
      </button>
    )}
    <TesterTools />
    </div>
    </header>

    <BetaBanner />
    <UpdateBanner busy={isBusy || isRecording || isStartingCapture} />

    <main className="app__main">
    <DropZone
    hasItems={queue.length > 0}
    onPaths={handlePaths}
    disabled={isBusy || isRecording}
    />

    <QueueList
    items={queue}
    selectedId={selectedId}
    onSelect={showQueueItem}
    onRemove={removeQueueItem}
    disabled={isBusy || isRecording}
    />

    <div className="actions">
    {audioSources.length > 0 && (
      <select
      className="btn"
      value={selectedSourceId}
      onChange={(e) => setSelectedSourceId(e.target.value)}
      disabled={isBusy || isRecording}
      >
      {mixSupported && <option value="mix">{t("sourceMix")}</option>}
      {audioSources.map((src) => {
        const label =
        src.id === "default-system"
        ? t("sourceDefaultSystem")
        : src.id === "default-mic"
        ? t("sourceDefaultMic")
        : `${src.kind === "system" ? "🔊" : "🎤"} ${src.name}`;
        return (
          <option key={src.id} value={src.id}>
          {label}
          </option>
        );
      })}
      </select>
    )}

    {selectedSourceId === "mix" && (
      <>
      <select
      className="btn"
      aria-label={t("mixSystemLabel")}
      title={t("mixSystemLabel")}
      value={mixSystemId}
      onChange={(e) => setMixSystemId(e.target.value)}
      disabled={isBusy || isRecording || isStartingCapture}
      >
      {audioSources.filter((src) => src.kind === "system").map((src) => (
        <option key={src.id} value={src.id}>
        🔊 {src.id === "default-system" ? t("sourceDefaultSystem") : src.name}
        </option>
      ))}
      </select>
      <select
      className="btn"
      aria-label={t("mixMicLabel")}
      title={t("mixMicLabel")}
      value={mixMicId}
      onChange={(e) => setMixMicId(e.target.value)}
      disabled={isBusy || isRecording || isStartingCapture}
      >
      {audioSources.filter((src) => src.kind === "mic").map((src) => (
        <option key={src.id} value={src.id}>
        🎤 {src.id === "default-mic" ? t("sourceDefaultMic") : src.name}
        </option>
      ))}
      </select>
      </>
    )}

    {canRecord && (!isRecording ? (
      <button
      className="btn"
      disabled={isBusy || isStartingCapture}
      onClick={handleStartCapture}
      >
      {isStartingCapture
        ? t("recordStarting")
        : t("recordAudio")}
      </button>
    ) : (
      <button
      className="btn btn--danger"
      onClick={handleStopCapture}
      >
      {t("recordStop")}
      </button>
    ))}

    {canRecord && canLive && (
      <button
      className="btn"
      aria-pressed={liveEnabled}
      title={t("liveHint")}
      onClick={toggleLive}
      disabled={isRecording || isStartingCapture}
      >
      {liveEnabled ? t("liveOn") : t("liveOff")}
      </button>
    )}

    {canRecord && canLive && liveEnabled && (
      <select
      className="btn"
      aria-label={t("liveTranslateLabel")}
      title={t("liveTranslateHint")}
      value={liveTranslateTo}
      onChange={(e) => changeLiveTranslate(e.target.value)}
      disabled={isRecording || isStartingCapture}
      >
      <option value="">{t("liveTranslateOff")}</option>
      <option value="pl">{t("liveTranslateTo")} polski</option>
      <option value="en">{t("liveTranslateTo")} English</option>
      <option value="de">{t("liveTranslateTo")} Deutsch</option>
      </select>
    )}

    <select
    className="btn"
    value={language}
    onChange={(e) => setLanguage(e.target.value)}
    disabled={isBusy || isRecording}
    >
    <option value="pl">{t("langPolish")}</option>
    <option value="en">{t("langEnglish")}</option>
    <option value="de">{t("langGerman")}</option>
    <option value="">{t("langAuto")}</option>
    </select>

    <button
    className="btn"
    aria-pressed={diarizeEnabled}
    title={t("diarizeHint")}
    onClick={toggleDiarize}
    disabled={isBusy || isRecording || diarizeDownload !== null}
    >
    {diarizeEnabled ? t("diarizeOn") : t("diarizeOff")}
    </button>


    {diarizeEnabled && (
      <label className="speakers-count" title={t("diarizeCountLabel")}>
      {t("diarizeCountLabel")}
      <input
      type="number"
      min={1}
      max={20}
      className="speakers-count__input"
      value={numSpeakers}
      placeholder={t("diarizeCountAuto")}
      onChange={(e) => setNumSpeakers(e.target.value)}
      disabled={isBusy || isRecording}
      />
      </label>
    )}

    {!isBusy ? (
      <button
      className="btn btn--primary"
      disabled={pendingItems().length === 0 || isRecording}
      onClick={handleTranscribe}
      >
      {t("transcribe")}
      </button>
    ) : (
      <button
      className="btn btn--danger"
      onClick={handleCancel}
      >
      {t("cancel")}
      </button>
    )}

    {(queue.length > 0 || historyName) && !isBusy && !isRecording && (
      <button className="btn btn--danger" onClick={clearAll}>
      {t("clear")}
      </button>
    )}
    </div>

    {selectedSourceId === "mix" && !isBusy && (
      <div className="progress__hint">🎧 {t("mixHint")}</div>
    )}

    {canLive && liveEnabled && liveTranslateTo === "pl" && activeLlmId === "qwen2.5-3b" && (
      <div className="progress__hint">⚠ {t("weakPolishModel")}</div>
    )}

    {diarizeDownload !== null && (
      <div className="progress__hint">
      {t("diarizeDownloading").replace("{p}", String(diarizeDownload))}
      </div>
    )}

    {lowMemory && !appleInUse && <div className="progress__hint">⚠ {lowMemoryText(lowMemory)}</div>}
    {deviceLost && <div className="progress__hint">⚠ {t("deviceLost")}</div>}

    {appleChosen && !appleInUse && (
      <div className={modelReady ? "progress__hint" : "error"}>
      {modelReady
        ? t(language === "" ? "engineAppleAutoNote" : "engineAppleLangNote")
        : `⚠ ${t(language === "" ? "engineAppleAutoNeedsWhisper" : "engineAppleNeedsWhisper")}`}
      </div>
    )}
    {appleInUse && vocabulary.trim() && (
      <div className="progress__hint">⚠ {t("engineAppleNoVocabulary")}</div>
    )}

    {(liveActive || liveCaptions.length > 0 || liveError || liveTranslationError) && (
      <LiveCaptions
      captions={liveCaptions}
      error={liveError}
      translateTo={liveSessionTranslateTo}
      translations={liveTranslations}
      translationError={liveTranslationError}
      fallback={liveFallback}
      loadingModel={liveLoadingModel}
      />
    )}

    {isBusy && (
      <ProgressBar
      progress={progress}
      label={
        queuePos && queuePos.total > 1
        ? `${stage === "diarize" ? t("diarizeProgress") : t("progressLabel")} · ${t("queueFileOf")
          .replace("{n}", String(queuePos.n))
          .replace("{total}", String(queuePos.total))}`
        : stage === "diarize"
          ? t("diarizeProgress")
          : t("progressLabel")
      }
      />
    )}

    {status === "transcribing" && !firstTranscriptionDone && (
      <div className="progress__hint">{t("firstTranscriptionHint")}</div>
    )}

    {status === "cancelled" && (
      <div
      className="error"
      style={{
        color: "var(--text-dim)",
                                background: "transparent",
                                borderColor: "var(--border)",
      }}
      >
      {queue.some((i) => i.status === "waiting" || i.status === "cancelled") && queue.length > 1
        ? t("queueCancelled")
        : t("cancelled")}
      </div>
    )}

    {error && <div className="error">⚠ {error}</div>}

    {speakers.length > 0 && (
      <div className="speakers" title={t("speakerRenameHint")}>
      <span className="speakers__title">{t("speakersTitle")}:</span>
      {speakers.map((id) => (
        <input
        key={id}
        className="speakers__name"
        value={speakerNames[id] ?? ""}
        placeholder={defaultSpeakerName(id)}
        aria-label={defaultSpeakerName(id)}
        maxLength={40}
        onChange={(e) => setSpeakerNames((names) => ({ ...names, [id]: e.target.value }))}
        />
      ))}
      </div>
    )}

    {speakers.length > 0 && speakersLimitMs !== null && (
      <div className="progress__hint">
      {t("speakersLimited").replace("{min}", String(Math.round(speakersLimitMs / 60000)))}{" "}
      {!license && <ProUpsell onHaveKey={() => setShowLicense(true)} />}
      </div>
    )}

    <TranscriptionView
    text={displayText}
    segments={segments}
    speakerName={speakers.length > 0 ? speakerName : undefined}
    placeholder={t("transcriptionPlaceholder")}
    timestampsLabel={t("showTimestamps")}
    />

    <ExportButtons
    disabled={!displayText}
    onExportTxt={handleExportTxt}
    onExportSrt={handleExportSrt}
    onExportVtt={handleExportVtt}
    onExportPdf={handleExportPdf}
    onExportDocx={handleExportDocx}
    exportTxtLabel={t("exportTxt")}
    exportSrtLabel={t("exportSrt")}
    exportVttLabel={t("exportVtt")}
    exportPdfLabel={t("exportPdf")}
    exportDocxLabel={t("exportDocx")}
    />

    {text && status === "done" && (
      <AiSummaryPanel
      key={viewKey}
      text={displayText}
      language={language}
      baseName={exportBaseName()}
      disabled={isBusy || isRecording}
      backend={llmBackend}
      activeLlmId={activeLlmId}
      llmDevice={llmDevice}
      onSelectLlm={selectLlm}
      onRefreshBackend={() => refreshLlmBackend()}
      proStatus={proStatus}
      onProUsed={refreshProStatus}
      onHaveKey={() => setShowLicense(true)}
      />
    )}
    </main>

    {showHistory && (
      <HistoryPanel
      enabled={historyEnabled}
      onEnabledChange={updateHistoryEnabled}
      onOpen={openHistoryEntry}
      onClose={() => setShowHistory(false)}
      />
    )}

    {showLicense && (
      <LicensePanel
      license={license}
      onChange={setLicense}
      onClose={() => setShowLicense(false)}
      limits={proStatus?.limits}
      />
    )}

    {showSettings && (
      <SettingsPanel
      engine={appleAvailable ? engine : null}
      onEngine={chooseEngine}
      models={models}
      activeModelId={activeModelId}
      onSelectModel={selectModel}
      onModelsChanged={(updated) => {
        setModels(updated);
        setModelReady(updated.some((m) => m.installed));
      }}
      devices={devices}
      whisperDevice={whisperDevice}
      onWhisperDevice={chooseWhisperDevice}
      llmDevice={llmDevice}
      onLlmDevice={chooseLlmDevice}
      vadEnabled={vadEnabled}
      onToggleVad={toggleVad}
      vocabulary={vocabulary}
      onVocabulary={updateVocabulary}
      llmBackend={llmBackend}
      activeLlmId={activeLlmId}
      onSelectLlm={selectLlm}
      onRefreshLlm={() => refreshLlmBackend()}
      onClose={() => setShowSettings(false)}
      />
    )}
    </div>
  );
}
