import { useEffect, useRef, useState, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  downloadModel,
  Engine,
  getSystemInfo,
  listLlmModels,
  listModels,
  listOllamaModels,
  OllamaModelInfo,
  SystemInfo,
  WhisperModelInfo,
} from "../lib/tauri";
import { useLanguage } from "../LanguageContext";
import { modelNotes } from "../i18n";
import { Notice } from "./controls";
import { Logo } from "./Icon";
import { bestInstalledLlm, FitBadge, formatGb, recommendLlm, recommendWhisper, SystemInfoLine } from "./ModelFit";

type Props = {
  /** Czy można wybrać wbudowany silnik macOS (macOS 26+). */
  appleAvailable: boolean;
  /** Wybrany model Whisper (`null` = bez pobierania, tylko silnik macOS), model AI (`null` = pominięty) i silnik. */
  onFinish: (whisperId: string | null, llmId: string | null, engine: Engine) => void;
};

type ProgressPayload = { model_id: string; percent: number };

/** Pusty wybór = pominięcie asystenta AI. */
const SKIP = "";

/**
 * Pierwsze uruchomienie: użytkownik widzi, ile pamięci ma komputer i ile
 * potrzebuje każdy model, i sam wybiera. Ocena dopasowania tylko podpowiada.
 */
export function SetupWizard({ appleAvailable, onFinish }: Props) {
  const { t, lang } = useLanguage();
  const [sys, setSys] = useState<SystemInfo | null>(null);
  const [whisperModels, setWhisperModels] = useState<WhisperModelInfo[]>([]);
  const [llmModels, setLlmModels] = useState<WhisperModelInfo[]>([]);
  const [ollamaModels, setOllamaModels] = useState<OllamaModelInfo[]>([]);
  const [whisperId, setWhisperId] = useState("");
  const [llmId, setLlmId] = useState(SKIP);
  const [engine, setEngine] = useState<Engine>("whisper");
  const [recommended, setRecommended] = useState<{ whisper: string | null; llm: string | null }>({
    whisper: null,
    llm: null,
  });
  const [downloading, setDownloading] = useState<{ name: string; percent: number } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const downloadingIdRef = useRef<string | null>(null);

  useEffect(() => {
    (async () => {
      const [info, whisper, llm, ollama] = await Promise.all([
        getSystemInfo().catch(() => null),
        listModels(),
        listLlmModels(),
        listOllamaModels().catch(() => []),
      ]);
      setSys(info);
      setWhisperModels(whisper);
      setLlmModels(llm);
      setOllamaModels(ollama);

      const recWhisper = recommendWhisper(whisper);
      const recLlm = recommendLlm(llm, lang);
      setRecommended({ whisper: recWhisper, llm: recLlm });
      // Zainstalowany model ma pierwszeństwo — nie każemy pobierać drugi raz.
      setWhisperId(whisper.find((m) => m.installed)?.id ?? recWhisper ?? "small");
      setLlmId(bestInstalledLlm(llm, lang) ?? SKIP);
    })().catch((e) => setError(e?.message ?? String(e)));
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    listen<ProgressPayload>("model-download-progress", (event) => {
      if (event.payload.model_id === downloadingIdRef.current) {
        setDownloading((d) => (d ? { ...d, percent: event.payload.percent } : d));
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

  // Przy silniku macOS Whisper jest nieobowiązkowy (SKIP = nie pobieraj).
  const selectedWhisper = whisperModels.find((m) => m.id === whisperId);
  const canStart = !!selectedWhisper || (engine === "apple" && whisperId === SKIP);
  const selectedLlm = llmModels.find((m) => m.id === llmId);
  const toDownload = [selectedWhisper, selectedLlm].filter(
    (m): m is WhisperModelInfo => !!m && !m.installed
  );
  const totalDownloadMb = toDownload.reduce((sum, m) => sum + m.approx_size_mb, 0);

  async function handleStart() {
    setError(null);
    try {
      for (const m of toDownload) {
        downloadingIdRef.current = m.id;
        setDownloading({ name: m.name, percent: 0 });
        await downloadModel(m.id);
      }
      onFinish(whisperId === SKIP ? null : whisperId, llmId === SKIP ? null : llmId, engine);
    } catch (e: any) {
      setError(e?.message ?? String(e));
    } finally {
      downloadingIdRef.current = null;
      setDownloading(null);
    }
  }

  const busy = downloading !== null;
  const notes = modelNotes[lang];

  return (
    <div className="setup">
      <div className="setup__inner">
        <div>
          <Logo size={48} />
          <h1>{t("setupTitle")}</h1>
          <p className="setup__intro">{t("setupIntro")}</p>
          <SystemInfoLine info={sys} />
        </div>

        {appleAvailable && (
          <Section title={t("engineSetupTitle")}>
            <ModelOption
              name={t("engineWhisper")}
              note={t("engineWhisperNote")}
              recommended
              checked={engine === "whisper"}
              disabled={busy}
              onSelect={() => {
                setEngine("whisper");
                if (whisperId === SKIP) setWhisperId(whisperModels.find((m) => m.installed)?.id ?? recommended.whisper ?? "small");
              }}
            />
            <ModelOption
              name={t("engineAppleName")}
              note={t("engineAppleNote")}
              checked={engine === "apple"}
              disabled={busy}
              onSelect={() => setEngine("apple")}
            />
          </Section>
        )}

        <Section title={engine === "apple" ? t("engineWhisperOptionalTitle") : t("setupWhisperTitle")}>
          {engine === "apple" && (
            <ModelOption
              name={t("engineSkipWhisper")}
              checked={whisperId === SKIP}
              disabled={busy}
              onSelect={() => setWhisperId(SKIP)}
            />
          )}
          {whisperModels.map((m) => (
            <ModelOption
              key={m.id}
              name={m.name}
              note={notes[m.id]}
              downloadMb={m.installed ? null : m.approx_size_mb}
              memoryGb={m.memory_gb}
              fit={m.fit}
              installed={m.installed}
              recommended={m.id === recommended.whisper}
              checked={whisperId === m.id}
              disabled={busy}
              onSelect={() => setWhisperId(m.id)}
            />
          ))}
        </Section>

        <Section title={t("setupLlmTitle")}>
          <ModelOption
            name={t("setupSkipLlm")}
            checked={llmId === SKIP}
            disabled={busy}
            onSelect={() => setLlmId(SKIP)}
          />
          {llmModels.map((m) => (
            <ModelOption
              key={m.id}
              name={m.name}
              note={notes[m.id]}
              downloadMb={m.installed ? null : m.approx_size_mb}
              memoryGb={m.memory_gb}
              fit={m.fit}
              installed={m.installed}
              recommended={m.id === recommended.llm}
              checked={llmId === m.id}
              disabled={busy}
              onSelect={() => setLlmId(m.id)}
            />
          ))}
          {ollamaModels.length > 0 && (
            <>
              <div className="hint">{t("setupOllamaGroup")}</div>
              {ollamaModels.map((m) => (
                <ModelOption
                  key={m.id}
                  name={m.name}
                  downloadMb={null}
                  memoryGb={m.memory_gb}
                  fit={m.fit}
                  checked={llmId === m.id}
                  disabled={busy}
                  onSelect={() => setLlmId(m.id)}
                />
              ))}
            </>
          )}
        </Section>

        {error && <Notice kind="error">{error}</Notice>}

        {downloading ? (
          <div>
            <div className="progress">
              <div className="progress__fill" style={{ width: `${downloading.percent}%` }} />
            </div>
            <div className="hint">
              {t("setupDownloading")} {downloading.name}… {downloading.percent}%
            </div>
          </div>
        ) : (
          <div style={{ display: "flex", alignItems: "center", gap: 12, flexWrap: "wrap" }}>
            <button className="btn btn--primary" disabled={!canStart} onClick={handleStart}>
              {toDownload.length > 0 ? t("setupStart") : t("setupStartNoDownload")}
            </button>
            {totalDownloadMb > 0 && (
              <span className="hint">
                {t("setupDownloadSize")}: {formatGb(totalDownloadMb / 1024, lang)}
              </span>
            )}
          </div>
        )}
      </div>
    </div>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="options">
      <h2>{title}</h2>
      {children}
    </section>
  );
}

type OptionProps = {
  name: string;
  note?: string;
  downloadMb?: number | null;
  memoryGb?: number;
  fit?: WhisperModelInfo["fit"];
  installed?: boolean;
  recommended?: boolean;
  checked: boolean;
  disabled: boolean;
  onSelect: () => void;
};

function ModelOption({
  name,
  note,
  downloadMb,
  memoryGb,
  fit,
  installed,
  recommended,
  checked,
  disabled,
  onSelect,
}: OptionProps) {
  const { t, lang } = useLanguage();
  const details: string[] = [];
  if (installed) details.push(t("setupInstalled"));
  else if (downloadMb) details.push(`${t("setupDownloadSize")} ${formatGb(downloadMb / 1024, lang)}`);
  if (memoryGb) details.push(`${t("setupNeeds")} ${formatGb(memoryGb, lang)}`);

  return (
    <label className="option">
      <input type="radio" checked={checked} disabled={disabled} onChange={onSelect} />
      <span className="option__text">
        <strong>{name}</strong>
        {note && <span className="hint">{note}</span>}
        {details.length > 0 && <span className="hint">{details.join(" · ")}</span>}
        {checked && fit === "insufficient" && <span className="hint hint--error">{t("setupInsufficientWarn")}</span>}
      </span>
      {recommended && <span className="badge badge--running">{t("setupRecommended")}</span>}
      {fit && <FitBadge fit={fit} />}
    </label>
  );
}
