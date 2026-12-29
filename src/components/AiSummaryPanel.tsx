import { useEffect, useMemo, useRef, useState } from "react";
import { marked } from "marked";
import DOMPurify from "dompurify";
import { listen } from "@tauri-apps/api/event";
import {
  activeLlmLabel,
  cancelSummary,
  copyToClipboard,
  exportTxt,
  LlmBackendStatus,
  MAX_QUESTION_CHARS,
  ProStatus,
  SummaryChunkPayload,
  SummaryProgressPayload,
  SummaryMode,
  summarizeTranscript,
} from "../lib/tauri";
import { aiNotice, withAiLabel } from "../lib/aiLabel";
import { useLanguage } from "../LanguageContext";
import { Notice, Segmented } from "./controls";
import { Icon } from "./Icon";
import { ModelManager } from "./ModelManager";
import { ProUpsell, proHint } from "./ProUpsell";

/** Odległość od dołu (px), przy której uznajemy, że użytkownik "jest na końcu". */
const STICK_THRESHOLD_PX = 40;

/**
 * Markdown → bezpieczny HTML. Wynik modelu zależy od treści nagrania,
 * więc HTML musi przejść przez DOMPurify (okno Tauri ma dostęp do API aplikacji).
 */
function renderMarkdown(md: string): string {
  const html = marked.parse(md, { async: false, gfm: true, breaks: true }) as string;
  return DOMPurify.sanitize(html, { USE_PROFILES: { html: true } });
}

type Status = "idle" | "running" | "done" | "error" | "cancelled";

type Props = {
  /** Tekst transkrypcji do przetworzenia. */
  text: string;
  /** Język transkrypcji ("pl" / "en" / "" = auto). */
  language: string;
  /** Bazowa nazwa pliku do eksportu. */
  baseName: string;
  /** Blokada, np. w trakcie transkrypcji lub nagrywania. */
  disabled?: boolean;
  /** Stan backendu AI (współdzielony z nagłówkiem aplikacji). */
  backend: LlmBackendStatus | null;
  activeLlmId: string | undefined;
  /** Karta dla modelu AI ("" = automatycznie, "cpu" = procesor). */
  llmDevice: string;
  onSelectLlm: (id: string) => void;
  onRefreshBackend: () => void;
  /** Stan Pro (limity wersji darmowej); `null` przed odczytem. */
  proStatus?: ProStatus | null;
  /** Po wyniku asystenta: odśwież stan Pro (licznik użyć). */
  onProUsed?: () => void;
  /** „Mam klucz”: otwórz okno licencji. */
  onHaveKey?: () => void;
  /** „Do notatki”: dopisz wynik (Markdown) i nazwę modelu. Brak, gdy notatki nie ma. */
  onToNote?: (markdown: string, model: string | null) => void;
};

export function AiSummaryPanel({
  text,
  language,
  baseName,
  disabled = false,
  backend,
  activeLlmId,
  llmDevice,
  onSelectLlm,
  onRefreshBackend,
  proStatus = null,
  onProUsed,
  onHaveKey,
  onToNote,
}: Props) {
  const { t } = useLanguage();

  const [mode, setMode] = useState<SummaryMode>("summary");
  const [status, setStatus] = useState<Status>("idle");
  const [output, setOutput] = useState("");
  // Wersja darmowa: wynik dotyczy tylko początku tekstu (pokazuje ProUpsell, zadanie 5).
  const [previewed, setPreviewed] = useState(false);
  // „Redakcja”: ile procent tekstu zostało, gdy model go skrócił.
  const [lengthPercent, setLengthPercent] = useState<number | null>(null);
  const [backendLabel, setBackendLabel] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [progress, setProgress] = useState<SummaryProgressPayload | null>(null);
  const [showManager, setShowManager] = useState(false);
  // „Własne pytanie”: treść pola i pytanie, na które odpowiada bieżący wynik.
  const [question, setQuestion] = useState("");
  const [askedQuestion, setAskedQuestion] = useState<string | null>(null);

  // Zdarzenia przychodzą asynchronicznie — ref + run_id, żeby listener nie łapał
  // fragmentów ze starych (anulowanych) zadań.
  const runningRef = useRef(false);
  const outputRef = useRef<HTMLDivElement>(null);
  // Auto-przewijanie aktywne, dopóki użytkownik sam nie przewinie w górę.
  const stickToBottomRef = useRef(true);
  // Wynik z pytaniem na górze: tak trafia też do notatki, schowka i pliku.
  const questionLabel = t("aiQuestionLabel");
  const fullOutput = useMemo(
    () => (askedQuestion && output ? `**${questionLabel}:** ${askedQuestion}\n\n${output}` : output),
    [askedQuestion, output, questionLabel]
  );
  const renderedOutput = useMemo(() => renderMarkdown(fullOutput), [fullOutput]);
  const taskIdRef = useRef(0);

  const isRunning = status === "running";
  const hasBackend = !!backend?.active_backend;
  const active = activeLlmLabel(backend);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    listen<SummaryChunkPayload>("ai-summary-chunk", (event) => {
      if (!runningRef.current || event.payload.run_id !== taskIdRef.current) return;
      const { chunk, backend } = event.payload;
      setBackendLabel(backend);
      if (chunk) setOutput((prev) => prev + chunk);
    }).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      if (unlisten) unlisten();
    };
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    listen<SummaryProgressPayload>("ai-summary-progress", (event) => {
      if (runningRef.current && event.payload.run_id === taskIdRef.current) {
        setProgress(event.payload);
      }
    }).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      if (unlisten) unlisten();
    };
  }, []);

  // Nowa transkrypcja = stary wynik AI jest nieaktualny.
  useEffect(() => {
    if (runningRef.current) return;
    setOutput("");
    setPreviewed(false);
    setLengthPercent(null);
    setBackendLabel(null);
    setAskedQuestion(null);
    setStatus("idle");
    setError(null);
  }, [text]);

  const trimmedQuestion = question.trim();
  const needsQuestion = mode === "question" && !trimmedQuestion;

  async function handleRun() {
    if (needsQuestion) return;
    const asked = mode === "question" ? trimmedQuestion : null;
    const taskId = ++taskIdRef.current;
    setAskedQuestion(asked);
    runningRef.current = true;
    setStatus("running");
    setOutput("");
    setPreviewed(false);
    setLengthPercent(null);
    setBackendLabel(null);
    setError(null);
    setCopied(false);
    setProgress(null);
    stickToBottomRef.current = true;

    // Model mógł się zmienić (np. Ollama wyłączona) — odśwież etykietę.
    onRefreshBackend();
    try {
      const result = await summarizeTranscript(taskId, text, mode, language, activeLlmId, llmDevice, asked ?? undefined);
      if (taskIdRef.current !== taskId) return;
      // Pełny wynik z backendu jest źródłem prawdy (na wypadek zgubionych zdarzeń).
      setOutput(result.text);
      setPreviewed(result.preview);
      setLengthPercent(result.cleanup_percent);
      setStatus("done");
      onProUsed?.();
    } catch (e: any) {
      if (taskIdRef.current !== taskId) return;
      setStatus("error");
      setError(e?.message ?? String(e));
    } finally {
      if (taskIdRef.current === taskId) runningRef.current = false;
    }
  }

  useEffect(() => {
    const el = outputRef.current;
    if (el && isRunning && stickToBottomRef.current) {
      el.scrollTop = el.scrollHeight;
    }
  }, [renderedOutput, isRunning]);

  function handleOutputScroll() {
    const el = outputRef.current;
    if (!el) return;
    stickToBottomRef.current =
      el.scrollHeight - el.scrollTop - el.clientHeight < STICK_THRESHOLD_PX;
  }

  async function handleCancel() {
    taskIdRef.current++;
    runningRef.current = false;
    setStatus("cancelled");
    try {
      await cancelSummary();
    } catch (e) {
      console.error("Błąd anulowania AI:", e);
    }
  }

  const aiTexts = { aiGenerated: t("aiGenerated") };

  async function handleCopy() {
    try {
      await copyToClipboard(withAiLabel(fullOutput, aiTexts, backendLabel));
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch (e: any) {
      setError(e?.message ?? String(e));
    }
  }

  async function handleExport() {
    try {
      await exportTxt(withAiLabel(fullOutput, aiTexts, backendLabel), `${baseName}-${mode}.txt`);
    } catch (e: any) {
      setError(e?.message ?? String(e));
    }
  }

  const backendInfo =
    backend === null
      ? t("aiBackendChecking")
      : active
        ? `${t("aiModelLabel")}: ${active.model} · ${active.backend}`
        : t("aiBackendNone");

  return (
    <section className="card assistant" id="assistant" aria-labelledby="assistant-title">
      <div className="assistant__header">
        <h2 id="assistant-title"><Icon name="sparkles" />{t("aiTitle")}</h2>
        <span className={hasBackend || backend === null ? "hint" : "hint hint--error"}>{backendInfo}</span>
      </div>

      <div className="assistant__bar">
        <Segmented
          label={t("aiModeLabel")}
          value={mode}
          onChange={setMode}
          disabled={disabled || isRunning}
          options={[
            { value: "summary", label: t("aiModeSummary") },
            { value: "action_items", label: t("aiModeActionItems") },
            { value: "cleanup", label: t("aiModeCleanup") },
            { value: "question", label: t("aiModeQuestion") },
          ]}
        />
        <span className="toolbar__space" />
        {output && !isRunning && (
          <>
            {onToNote && (
              <button type="button" className="btn btn--ghost" disabled={disabled} onClick={() => onToNote(fullOutput, backendLabel)}>
                <Icon name="note" size={16} />
                {t("noteFromAi")}
              </button>
            )}
            <button type="button" className="btn btn--ghost" onClick={handleCopy}>
              <Icon name={copied ? "check" : "copy"} size={16} />
              {t(copied ? "aiCopied" : "aiCopy")}
            </button>
            <button type="button" className="btn btn--ghost" onClick={handleExport}>
              <Icon name="download" size={16} />
              {t("aiExport")}
            </button>
          </>
        )}
        <button type="button" className="btn btn--ghost" disabled={isRunning} onClick={() => setShowManager(true)}>
          {t("aiModelsButton")}
        </button>
        {!isRunning ? (
          <button type="button" className="btn btn--accent" disabled={disabled || !text || !hasBackend || needsQuestion} onClick={handleRun}>
            {t("aiRun")}
          </button>
        ) : (
          <button type="button" className="btn" onClick={handleCancel}>
            {t("aiCancel")}
          </button>
        )}
      </div>

      {mode === "question" && (
        <input
          type="text"
          className="input"
          aria-label={t("aiModeQuestion")}
          placeholder={t("aiQuestionPlaceholder")}
          maxLength={MAX_QUESTION_CHARS}
          value={question}
          disabled={disabled || isRunning}
          onChange={(e) => setQuestion(e.target.value)}
          onKeyDown={(e) => {
            // Enter uruchamia pytanie; podczas pisania polskich znaków przez IME nie.
            if (e.key === "Enter" && !e.nativeEvent.isComposing && text && hasBackend && !disabled) {
              e.preventDefault();
              handleRun();
            }
          }}
          autoFocus
        />
      )}

      {!isRunning && proStatus?.limits && !proStatus.pro && (
        <div className="hint">{proHint(t, proStatus.summarize_left, "proPreviewSummary")}</div>
      )}

      {isRunning && (
        <div className="hint">
          {active
            ? `${output || progress ? t("aiAnalyzing") : t("aiStartingModel")}: ${active.model} (${active.backend})…`
            : output
              ? t("aiRunning")
              : t("aiStarting")}
          {progress &&
            ` — ${
              progress.phase === "combine"
                ? t("aiProgressCombine")
                : `${t("aiProgressChunk")} ${progress.step}/${progress.total}`
            }`}
        </div>
      )}

      {status === "cancelled" && (
        <div className="hint">{t("aiCancelled")}</div>
      )}

      {error && <Notice kind="error">{error}</Notice>}

      {(output || isRunning) && (
        <div
          ref={outputRef}
          className="ai-output"
          onScroll={handleOutputScroll}
        >
          {output ? (
            <div
              className="ai-output__md"
              dangerouslySetInnerHTML={{ __html: renderedOutput }}
            />
          ) : (
            <div className="ai-output__placeholder">{t("aiOutputPlaceholder")}</div>
          )}
        </div>
      )}

      {lengthPercent !== null && !isRunning && output && (
        <Notice kind="warn">{t(lengthPercent < 100 ? "cleanupShortened" : "cleanupLengthened").replace("{n}", String(lengthPercent))}</Notice>
      )}

      {previewed && !isRunning && output && (
        <div className="hint">
          {t("summaryPreviewed")} {onHaveKey && <ProUpsell onHaveKey={onHaveKey} />}
        </div>
      )}

      {!isRunning && output && <div className="hint">{aiNotice(aiTexts, backendLabel)}</div>}

      {showManager && (
        <ModelManager
          kind="llm"
          activeModelId={activeLlmId ?? ""}
          onSelectModel={onSelectLlm}
          onModelsChanged={() => onRefreshBackend()}
          onClose={() => {
            setShowManager(false);
            onRefreshBackend();
          }}
        />
      )}
    </section>
  );
}
