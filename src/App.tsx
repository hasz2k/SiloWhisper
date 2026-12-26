import { useEffect, useMemo, useRef, useState } from "react";
import "./App.css";
import { UpdateBanner } from "./components/UpdateBanner";
import { LicensePanel } from "./components/LicensePanel";
import { ProUpsell } from "./components/ProUpsell";
import { DropZone } from "./components/DropZone";
import { speakerColor, TranscriptionView } from "./components/TranscriptionView";
import { type ExportFormat, ExportMenu } from "./components/ExportButtons";
import { Notice, Switch } from "./components/controls";
import { Icon } from "./components/Icon";
import { LiveScreen } from "./components/LiveScreen";
import { type CaptureChoice, type CaptureMode, CaptureSource, RecordButton, RecordTimer } from "./components/RecordControls";
import { Sidebar, type View } from "./components/Sidebar";
import { SetupWizard } from "./components/SetupWizard";
import { formatGb } from "./components/ModelFit";
import { SettingsPanel } from "./components/SettingsPanel";
import { HistoryPanel } from "./components/HistoryPanel";
import { QueueList, QueueItem } from "./components/QueueList";
import { AiSummaryPanel } from "./components/AiSummaryPanel";
import { MeetingStatsPanel } from "./components/MeetingStatsPanel";
import { meetingStats } from "./lib/meetingStats";
import { withStatsText } from "./lib/statsText";
import { translations } from "./i18n";
import { otherLanguageOptions, PARAKEET_UNSUPPORTED } from "./lib/languages";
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
  listParakeetModels,
  licenseStatus,
  getProStatus,
  type ProStatus,
  LicenseInfo,
  deleteModel,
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
const EXPORT_STATS_STORAGE_KEY = "ai-transkrypt.export-stats";
const VAD_ENABLED_STORAGE_KEY = "ai-transkrypt.vad-enabled";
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

  const [view, setView] = useState<View>("transcribe");
  const pageRef = useRef<HTMLElement>(null);
  useEffect(() => {
    pageRef.current?.scrollTo(0, 0);
  }, [view]);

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
  /** Język pokazanego tekstu (wybrany albo wykryty); puste = nieznany, np. starszy wpis z „auto”. */
  const [textLanguage, setTextLanguage] = useState("");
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
  /** Statystyki spotkania na końcu eksportu PDF i DOCX, domyślnie włączone. */
  const [exportStats, setExportStats] = useState<boolean>(() => {
    try {
      return localStorage.getItem(EXPORT_STATS_STORAGE_KEY) !== "0";
    } catch {
      return true;
    }
  });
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
  /** Początek nagrania (licznik czasu). */
  const [recordStartedAt, setRecordStartedAt] = useState<number | null>(null);
  /** Napisy na żywo (wersja testowa): czy system je ma, tekst bieżącego nagrania. */
  const [canLive, setCanLive] = useState(false);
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
  /** Co nagrać: mikrofon, dźwięk systemu albo oba naraz, i z których urządzeń. */
  const [captureMode, setCaptureMode] = useState<CaptureMode>("system");
  const [mixSupported, setMixSupported] = useState(false);
  const [systemSourceId, setSystemSourceId] = useState<string>("default-system");
  const [micSourceId, setMicSourceId] = useState<string>("default-mic");
  /** Plik ostatniego nagrania z napisami na żywo: dopóki czeka w kolejce, ekran napisów o tym mówi. */
  const [livePath, setLivePath] = useState<string | null>(null);
  /** Błąd nagrywania: widać go na ekranie transkrypcji i napisów, w odróżnieniu od błędów transkrypcji. */
  const [captureError, setCaptureError] = useState<string | null>(null);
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
      const saved = localStorage.getItem(ENGINE_STORAGE_KEY);
      return saved === "apple" || saved === "parakeet" ? saved : "whisper";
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
  /** Parakeet faktycznie w użyciu: wybrany i zna język nagrania (resztę przepisuje Whisper). */
  const parakeetInUse = engine === "parakeet" && !PARAKEET_UNSUPPORTED.includes(language);
  /** Pliki modelu Parakeet; null = jeszcze sprawdzamy. */
  const [parakeetModels, setParakeetModels] = useState<WhisperModelInfo[] | null>(null);
  const parakeetReady = parakeetModels !== null && parakeetModels.length > 0 && parakeetModels.every((m) => m.installed);
  const [parakeetDownload, setParakeetDownload] = useState<number | null>(null);
  async function refreshParakeet() {
    setParakeetModels(await listParakeetModels().catch(() => []));
  }
  useEffect(() => {
    refreshParakeet();
  }, []);
  /** Błąd pobierania albo usuwania modelu, pokazywany w Ustawieniach. */
  const [parakeetError, setParakeetError] = useState<string | null>(null);
  async function downloadParakeet() {
    setParakeetError(null);
    setParakeetDownload(0);
    try {
      // Najpierw małe pliki, na końcu enkoder (97% całości): jego postęp pokazujemy jako postęp pobierania.
      const missing = (await listParakeetModels()).filter((m) => !m.installed).sort((a, b) => a.approx_size_mb - b.approx_size_mb);
      for (const m of missing) await downloadModel(m.id);
    } catch (e: any) {
      setParakeetError(e?.message ?? String(e));
    } finally {
      setParakeetDownload(null);
      await refreshParakeet();
    }
  }
  async function deleteParakeet() {
    setParakeetError(null);
    try {
      for (const m of parakeetModels ?? []) await deleteModel(m.id);
    } catch (e: any) {
      setParakeetError(e?.message ?? String(e));
    }
    await refreshParakeet();
  }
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
      .replace("{have}", formatGb(low.device_gb, lang))
      .replace("{need}", formatGb(low.needed_gb, lang));
  }

  const currentTaskId = useRef<number>(0);

  const isBusy = status === "transcribing";
  /** Trwa transkrypcja albo nagrywanie: ustawienia, historia i kolejka poczekają. */
  const locked = isBusy || isRecording || isStartingCapture;

  function selectModel(id: string) {
    setActiveModelId(id);
    try {
      localStorage.setItem(ACTIVE_MODEL_STORAGE_KEY, id);
    } catch {
      // ignore storage errors
    }
  }

  /** Asystent pisze w języku pokazanego tekstu, a nie w tym, który jest teraz na liście. */
  const assistantLanguage = textLanguage || language || lang;

  async function refreshLlmBackend(llmId = activeLlmId) {
    try {
      setLlmBackend(await checkLlmBackend(assistantLanguage, llmId));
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

  // Model zapasowy asystenta zależy od języka tekstu.
  useEffect(() => {
    refreshLlmBackend();
  }, [assistantLanguage]);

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
    .then((list) => {
      setAudioSources(list);
      if (list.length > 0 && !list.some((s) => s.kind === "system")) setCaptureMode("mic");
    })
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
      if (event.payload.model_id === "parakeet-encoder") setParakeetDownload(event.payload.percent);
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

  async function handleStartCapture(withLive: boolean) {
    setError(null);
    setCaptureError(null);
    setIsStartingCapture(true);
    try {
      if (captureMode === "mix") {
        await startSystemCapture(systemSourceId, micSourceId);
      } else {
        await startSystemCapture(captureMode === "mic" ? micSourceId : systemSourceId);
      }
      setIsRecording(true);
      setRecordStartedAt(Date.now());
      setLivePath(null);
      setLiveCaptions([]);
      setLiveError(null);
      setLiveTranslations([]);
      setLiveTranslationError(null);
      setLiveFallback(null);
      setLiveLoadingModel("");
      setLiveActive(false);
      if (canLive && withLive) {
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
      setCaptureError(e?.message ?? String(e));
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
    const hadLive = liveActive && liveCaptions.length > 0;
    setLiveActive(false);
    setRecordStartedAt(null);
    try {
      const wavPath = await stopSystemCapture(recordingStem());
      setIsRecording(false);

      if (wavPath) {
        addToQueue([wavPath]);
        setLivePath(hadLive ? wavPath : null);
      }
    } catch (e: any) {
      setIsRecording(false);
      setCaptureError(e?.message ?? String(e));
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
    setView("transcribe");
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
    if (locked) return; // zmiana stanu na „gotowe” odblokowałaby program w trakcie pracy
    const item = queue.find((i) => i.id === id);
    if (!item || item.status !== "done") return;
    setSelectedId(id);
    setHistoryName(null);
    setViewKey((k) => k + 1);
    setText(item.text ?? "");
    setSegments(item.segments ?? []);
    setTextLanguage(item.language ?? "");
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
      setTextLanguage("");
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
    setTextLanguage("");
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

  function updateExportStats(value: boolean) {
    setExportStats(value);
    try {
      localStorage.setItem(EXPORT_STATS_STORAGE_KEY, value ? "1" : "0");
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
      setTextLanguage(entry.language === "auto" ? "" : entry.language);
      setSpeakersLimitMs(null);
      setProgress(0);
      setError(null);
      setStatus("done");
      setView("transcribe");
    } catch (e: any) {
      setError(e?.message ?? String(e));
      setView("transcribe");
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
    setTextLanguage("");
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
        if (parakeetInUse && !parakeetReady) {
          throw new Error(t("parakeetMissing"));
        }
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
          parakeetInUse ? "parakeet" : appleInUse ? "apple" : "whisper",
          whisperDevice
        );
        // Anulowanie albo wyczyszczenie kolejki: handleCancel / clearAll już zaktualizowały stan.
        if (currentTaskId.current !== taskId) return;

        patchQueueItem(item.id, { status: "done", text: result.text, segments: result.segments, language: result.language });
        anyDone = true;
        setProgress(100);
        setSelectedId(item.id);
        setViewKey((k) => k + 1);
        setText(result.text);
        setSegments(result.segments);
        setTextLanguage(result.language ?? "");
        setSpeakersLimitMs(result.speakers_limit_ms ?? null);
        refreshProStatus();
        if (historyEnabled && result.text.trim()) {
          historyAdd({
            file_name: item.name,
            language: result.language || "auto",
            model_id: parakeetInUse ? "parakeet-v3" : appleInUse ? "macos" : activeModelId,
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

  /** Tekst do PDF i DOCX: transkrypcja i, gdy włączone, statystyki (tylko po zakończeniu, jak panel). */
  function documentText(): string {
    if (!exportStats || status !== "done") return displayText;
    return withStatsText(displayText, meetingStats(segments), translations[lang], speakerName);
  }

  async function handleExport(format: ExportFormat) {
    const name = `${exportBaseName()}.${format}`;
    try {
      if (format === "txt") await exportTxt(displayText, name);
      else if (format === "srt") await exportSrt(segments, name, speakerNameList());
      else if (format === "vtt") await exportVtt(segments, name, speakerNameList());
      else if (format === "pdf") await exportPdf(documentText(), name);
      else await exportDocx(documentText(), name);
    } catch (e: any) {
      setError(e?.message ?? String(e));
    }
  }

  if (modelReady === null || appleAvailable === null) {
    return <div className="loading">{t("modelChecking")}</div>;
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
  const speechDevice =
    whisperDevice === "cpu"
      ? t("deviceCpuShort")
      : (devices.find((d) => d.id === whisperDevice) ?? devices[0])?.name;
  const speechModel = parakeetInUse ? `Parakeet v3 · ${t("deviceCpuShort")}` : appleInUse ? t("engineApple") : [activeWhisperName, speechDevice].filter(Boolean).join(" · ");
  // Krótka nazwa do paska bocznego, np. „Bielik 4.5B v3.0”.
  const aiModel = activeLlm
    ? activeLlm.model.replace(/ Instruct| \([^)]*\)/g, "") + (activeLlm.backend === "Ollama" ? " · Ollama" : "")
    : llmBackend === null ? "…" : null;

  const capture: CaptureChoice = {
    sources: audioSources,
    mixSupported,
    mode: captureMode,
    onMode: setCaptureMode,
    systemId: systemSourceId,
    onSystemId: setSystemSourceId,
    micId: micSourceId,
    onMicId: setMicSourceId,
    disabled: locked,
  };
  const pending = pendingItems().length;
  const stageLabel = stage === "diarize" ? t("diarizeProgress") : t("progressLabel");

  return (
    <div className="app">
      <Sidebar
        view={view}
        onView={setView}
        locked={locked}
        recording={isRecording}
        canLive={canRecord && canLive}
        speechModel={speechModel}
        aiModel={aiModel}
        license={license}
        proStatus={proStatus}
        onLicense={() => setShowLicense(true)}
      />

      <main className="page" ref={pageRef}>
        <UpdateBanner busy={locked} />

        {/* Ukryty, a nie odmontowany: wynik asystenta AI i trwająca praca zostają przy zmianie ekranu. */}
        <div className="page__view" hidden={view !== "transcribe"}>
          <header className="page__header">
            <div>
              <h1>{t("navTranscribe")}</h1>
              <p>{t("transcribeSubtitle")}</p>
            </div>
          </header>

          <div className={canRecord ? "sources" : undefined}>
            <DropZone onPaths={handlePaths} disabled={locked} />
            {canRecord && (
              <section className="card record" aria-label={t("recordTitle")}>
                <div className="record__header">
                  <h2>{t("recordTitle")}</h2>
                  <RecordTimer startedAt={recordStartedAt} />
                </div>
                <CaptureSource {...capture} />
                <RecordButton
                  recording={isRecording}
                  starting={isStartingCapture}
                  disabled={isBusy}
                  onStart={() => handleStartCapture(false)}
                  onStop={handleStopCapture}
                  startLabel={t("recordAudio")}
                />
              </section>
            )}
          </div>

          {captureMode === "mix" && !isBusy && <Notice>{t("mixHint")}</Notice>}

          <section className="card toolbar" aria-label={t("transcribeOptions")}>
            <label className="field field--inline" title={t("languageHint")}>
              <span className="field__label"><Icon name="globe" />{t("languageShort")}</span>
              <select className="select" value={language} onChange={(e) => setLanguage(e.target.value)} disabled={locked}>
                <option value="">{t("langAuto")}</option>
                <option value="pl">{t("langPolish")}</option>
                <option value="en">{t("langEnglish")}</option>
                <option value="de">{t("langGerman")}</option>
                <option disabled>──────────</option>
                {otherLanguageOptions(lang).map((o) => (
                  <option key={o.code} value={o.code}>{o.name}</option>
                ))}
              </select>
            </label>
            <Switch
              label={t("speakersTitle")}
              title={t("diarizeHint")}
              checked={diarizeEnabled}
              onChange={toggleDiarize}
              disabled={locked || diarizeDownload !== null}
            />
            {diarizeEnabled && (
              <label className="field field--inline">
                <span className="field__label">{t("diarizeCountLabel")}</span>
                <input
                  type="number"
                  min={1}
                  max={20}
                  className="input input--count"
                  value={numSpeakers}
                  placeholder={t("diarizeCountAuto")}
                  onChange={(e) => setNumSpeakers(e.target.value)}
                  disabled={locked}
                />
              </label>
            )}
            <Switch label={t("vadLabel")} title={t("vadHint")} checked={vadEnabled} onChange={toggleVad} disabled={locked} />
            <div className="toolbar__end">
              {(queue.length > 0 || historyName) && !locked && (
                <button type="button" className="btn btn--ghost" onClick={clearAll}>{t("clear")}</button>
              )}
              {isBusy ? (
                <button type="button" className="btn" onClick={handleCancel}>
                  <Icon name="stop" size={16} />
                  {t("cancel")}
                </button>
              ) : (
                <button type="button" className="btn btn--primary" disabled={pending === 0 || locked} onClick={handleTranscribe}>
                  <Icon name="play" />
                  {t("transcribe")}
                  {pending > 1 && ` (${pending})`}
                </button>
              )}
            </div>
          </section>

          {diarizeDownload !== null && <Notice>{t("diarizeDownloading").replace("{p}", String(diarizeDownload))}</Notice>}
          {parakeetInUse && parakeetModels !== null && !parakeetReady && <Notice kind="error">{t("parakeetMissing")}</Notice>}
          {engine === "parakeet" && !parakeetInUse && <Notice>{t("parakeetLangNote")}</Notice>}
          {parakeetInUse && vocabulary.trim() && <Notice kind="warn">{t("parakeetNoVocabulary")}</Notice>}
          {lowMemory && !appleInUse && !parakeetInUse && <Notice kind="warn">{lowMemoryText(lowMemory)}</Notice>}
          {deviceLost && <Notice kind="warn">{t("deviceLost")}</Notice>}
          {appleChosen && !appleInUse && (
            <Notice kind={modelReady ? "info" : "error"}>
              {t(
                modelReady
                  ? language === "" ? "engineAppleAutoNote" : "engineAppleLangNote"
                  : language === "" ? "engineAppleAutoNeedsWhisper" : "engineAppleNeedsWhisper"
              )}
            </Notice>
          )}
          {appleInUse && vocabulary.trim() && <Notice kind="warn">{t("engineAppleNoVocabulary")}</Notice>}
          {isBusy && !firstTranscriptionDone && <Notice>{t("firstTranscriptionHint")}</Notice>}
          {status === "cancelled" && (
            <Notice>
              {t(queue.length > 1 && queue.some((i) => i.status === "waiting" || i.status === "cancelled") ? "queueCancelled" : "cancelled")}
            </Notice>
          )}
          {captureError && <Notice kind="error">{captureError}</Notice>}
          {error && <Notice kind="error">{error}</Notice>}

          <QueueList
            items={queue}
            selectedId={selectedId}
            onSelect={showQueueItem}
            onRemove={removeQueueItem}
            disabled={locked}
            progress={progress}
            stageLabel={
              queuePos && queuePos.total > 1
                ? `${stageLabel} · ${t("queueFileOf").replace("{n}", String(queuePos.n)).replace("{total}", String(queuePos.total))}`
                : stageLabel
            }
            onCancel={handleCancel}
          />

          {displayText ? (
            <TranscriptionView
              name={selectedItem?.name ?? historyName ?? t("transcriptTitle")}
              text={displayText}
              segments={segments}
              speakerName={speakers.length > 0 ? speakerName : undefined}
              onError={setError}
              actions={
                <>
                  <ExportMenu onExport={handleExport} withStats={exportStats} onWithStatsChange={updateExportStats} />
                  {status === "done" && (
                    <button
                      type="button"
                      className="btn btn--accent"
                      onClick={() => document.getElementById("assistant")?.scrollIntoView({ block: "start" })}
                    >
                      <Icon name="sparkles" size={16} />
                      {t("aiTitle")}
                    </button>
                  )}
                </>
              }
            >
              {speakers.length > 0 && (
                <div className="speakers">
                  <span>{t("speakersTitle")}:</span>
                  {speakers.map((id) => (
                    <label key={id}>
                      <span className="speakers__dot" style={{ background: speakerColor(id) }} />
                      <input
                        className="input"
                        value={speakerNames[id] ?? ""}
                        placeholder={defaultSpeakerName(id)}
                        aria-label={defaultSpeakerName(id)}
                        maxLength={40}
                        onChange={(e) => setSpeakerNames((names) => ({ ...names, [id]: e.target.value }))}
                      />
                    </label>
                  ))}
                  <span>{t("speakerRenameHint")}</span>
                  {speakersLimitMs !== null && (
                    <span className="speakers__limit">
                      {t("speakersLimited").replace("{min}", String(Math.round(speakersLimitMs / 60000)))}{" "}
                      {!license && <ProUpsell onHaveKey={() => setShowLicense(true)} />}
                    </span>
                  )}
                </div>
              )}
              {status === "done" && (
                <MeetingStatsPanel segments={segments} speakerName={speakers.length > 0 ? speakerName : undefined} />
              )}
            </TranscriptionView>
          ) : (
            status === "done" && <div className="card empty">{t("transcriptEmpty")}</div>
          )}

          {text && status === "done" && (
            <AiSummaryPanel
              key={viewKey}
              text={displayText}
              language={assistantLanguage}
              baseName={exportBaseName()}
              disabled={locked}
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
        </div>

        {view === "live" && (
          <div className="page__view page__view--fill">
            <LiveScreen
              capture={capture}
              canRecord={canRecord}
              busy={isBusy}
              recording={isRecording}
              starting={isStartingCapture}
              startedAt={recordStartedAt}
              onStart={() => handleStartCapture(true)}
              onStop={handleStopCapture}
              active={liveActive}
              translateTo={liveTranslateTo}
              onTranslateTo={changeLiveTranslate}
              sessionTranslateTo={liveSessionTranslateTo}
              captions={liveCaptions}
              translations={liveTranslations}
              error={liveError}
              captureError={captureError}
              translationError={liveTranslationError}
              fallback={liveFallback}
              loadingModel={liveLoadingModel}
              weakPolish={activeLlmId === "qwen2.5-3b"}
              onSelectLlm={selectLlm}
              lowMemory={lowMemory ? lowMemoryText(lowMemory) : null}
              waitingInQueue={queue.some((i) => i.path === livePath && i.status === "waiting")}
              onOpenQueue={() => setView("transcribe")}
            />
          </div>
        )}

        {view === "history" && (
          <div className="page__view">
            <HistoryPanel enabled={historyEnabled} onEnabledChange={updateHistoryEnabled} onOpen={openHistoryEntry} />
          </div>
        )}

        {view === "settings" && (
          <div className="page__view">
            <SettingsPanel
              engine={engine === "apple" && !appleAvailable ? "whisper" : engine}
              appleAvailable={appleAvailable === true}
              onEngine={chooseEngine}
              parakeetReady={parakeetModels === null ? null : parakeetReady}
              parakeetDownload={parakeetDownload}
              parakeetError={parakeetError}
              onDownloadParakeet={downloadParakeet}
              onDeleteParakeet={deleteParakeet}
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
            />
          </div>
        )}
      </main>

      {showLicense && (
        <LicensePanel
          license={license}
          onChange={setLicense}
          onClose={() => setShowLicense(false)}
          limits={proStatus?.limits}
        />
      )}
    </div>
  );
}
