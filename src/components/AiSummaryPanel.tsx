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
  ProStatus,
  SummaryChunkPayload,
  SummaryProgressPayload,
  SummaryMode,
  summarizeTranscript,
} from "../lib/tauri";
import { useLanguage } from "../LanguageContext";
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
}: Props) {
  const { t, lang } = useLanguage();

  const [mode, setMode] = useState<SummaryMode>("summary");
  const [status, setStatus] = useState<Status>("idle");
  const [output, setOutput] = useState("");
  // Wersja darmowa: wynik dotyczy tylko początku tekstu (pokazuje ProUpsell, zadanie 5).
  const [previewed, setPreviewed] = useState(false);
  const [backendLabel, setBackendLabel] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [progress, setProgress] = useState<SummaryProgressPayload | null>(null);
  const [showManager, setShowManager] = useState(false);

  // Zdarzenia przychodzą asynchronicznie — ref + run_id, żeby listener nie łapał
  // fragmentów ze starych (anulowanych) zadań.
  const runningRef = useRef(false);
  const outputRef = useRef<HTMLDivElement>(null);
  // Auto-przewijanie aktywne, dopóki użytkownik sam nie przewinie w górę.
  const stickToBottomRef = useRef(true);
  const renderedOutput = useMemo(() => renderMarkdown(output), [output]);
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
    setBackendLabel(null);
    setStatus("idle");
    setError(null);
  }, [text]);

  async function handleRun() {
    const taskId = ++taskIdRef.current;
    runningRef.current = true;
    setStatus("running");
    setOutput("");
    setPreviewed(false);
    setBackendLabel(null);
    setError(null);
    setCopied(false);
    setProgress(null);
    stickToBottomRef.current = true;

    const llmLanguage = language || lang;
    // Model mógł się zmienić (np. Ollama wyłączona) — odśwież etykietę.
    onRefreshBackend();
    try {
      const result = await summarizeTranscript(taskId, text, mode, llmLanguage, activeLlmId, llmDevice);
      if (taskIdRef.current !== taskId) return;
      // Pełny wynik z backendu jest źródłem prawdy (na wypadek zgubionych zdarzeń).
      setOutput(result.text);
      setPreviewed(result.preview);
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

  async function handleCopy() {
    try {
      await copyToClipboard(output);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch (e: any) {
      setError(e?.message ?? String(e));
    }
  }

  async function handleExport() {
    try {
      await exportTxt(output, `${baseName}-${mode}.txt`);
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
    <section
      style={{
        border: "1px solid var(--border)",
        borderRadius: "var(--radius)",
        background: "var(--bg-elev)",
        padding: 16,
        display: "flex",
        flexDirection: "column",
        gap: 12,
      }}
    >
      <div
        style={{
          display: "flex",
          justifyContent: "space-between",
          alignItems: "center",
          gap: 12,
          flexWrap: "wrap",
        }}
      >
        <h2 style={{ margin: 0, fontSize: 16 }}>✨ {t("aiTitle")}</h2>
        <span
          style={{
            fontSize: 12,
            color: hasBackend || backend === null ? "var(--text-dim)" : "var(--danger)",
          }}
        >
          {backendInfo}
        </span>
      </div>

      <div className="actions">
        <select
          className="btn"
          value={mode}
          onChange={(e) => setMode(e.target.value as SummaryMode)}
          disabled={disabled || isRunning}
        >
          <option value="summary">{t("aiModeSummary")}</option>
          <option value="action_items">{t("aiModeActionItems")}</option>
          <option value="cleanup">{t("aiModeCleanup")}</option>
        </select>

        <button
          className="btn"
          disabled={isRunning}
          onClick={() => setShowManager(true)}
        >
          {t("aiModelsButton")}
        </button>

        {!isRunning ? (
          <button
            className="btn btn--primary"
            disabled={disabled || !text || !hasBackend}
            onClick={handleRun}
          >
            {t("aiRun")}
          </button>
        ) : (
          <button className="btn btn--danger" onClick={handleCancel}>
            {t("aiCancel")}
          </button>
        )}

        {!isRunning && proStatus?.limits && !proStatus.pro && (
          <span style={{ fontSize: 12, color: "var(--text-dim)" }}>
            {proHint(t, proStatus.summarize_left, "proPreviewSummary")}
          </span>
        )}

        {output && !isRunning && (
          <>
            <button className="btn" onClick={handleCopy}>
              {copied ? `✓ ${t("aiCopied")}` : t("aiCopy")}
            </button>
            <button className="btn" onClick={handleExport}>
              {t("aiExport")}
            </button>
          </>
        )}
      </div>

      {isRunning && (
        <div style={{ fontSize: 12, color: "var(--text-dim)" }}>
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
        <div style={{ fontSize: 12, color: "var(--text-dim)" }}>{t("aiCancelled")}</div>
      )}

      {error && <div className="error">⚠ {error}</div>}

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

      {previewed && !isRunning && output && (
        <div style={{ fontSize: 12, color: "var(--text-dim)" }}>
          {t("summaryPreviewed")} {onHaveKey && <ProUpsell onHaveKey={onHaveKey} />}
        </div>
      )}

      {backendLabel && !isRunning && output && (
        <div style={{ fontSize: 11, color: "var(--text-dim)" }}>
          {t("aiUsedBackend")}: {backendLabel}
        </div>
      )}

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
