import { useEffect, useRef, useState } from "react";
import { listLlmModels, type LiveCaption, type LiveFallback, type LiveTranslation, type WhisperModelInfo } from "../lib/tauri";
import { formatDecimal } from "../i18n";
import { languageName } from "../lib/languages";
import { useLanguage } from "../LanguageContext";
import { Notice, Segmented, Switch } from "./controls";
import { Icon } from "./Icon";
import { type CaptureChoice, CaptureSource, RecordButton, RecordTimer } from "./RecordControls";

const SIZE_STORAGE_KEY = "ai-transkrypt.live-size";
const ORIGINAL_STORAGE_KEY = "ai-transkrypt.live-original";
type Size = "s" | "m" | "l";

type Props = {
  capture: CaptureChoice;
  canRecord: boolean;
  busy: boolean;
  recording: boolean;
  starting: boolean;
  startedAt: number | null;
  onStart: () => void;
  onStop: () => void;
  /** Trwa nagranie z napisami; `false` przy nagraniu zaczętym na ekranie transkrypcji. */
  active: boolean;
  translateTo: string;
  onTranslateTo: (lang: string) => void;
  /** Język tłumaczenia bieżącego nagrania; puste = bez tłumaczenia. */
  sessionTranslateTo: string;
  captions: LiveCaption[];
  translations: LiveTranslation[];
  error: string | null;
  /** Błąd samego nagrywania. */
  captureError: string | null;
  translationError: string | null;
  /** Tłumaczy zapasowy model zamiast wybranego. */
  fallback: LiveFallback | null;
  /** Nazwa wczytywanego modelu tłumaczenia; puste = nic się nie wczytuje. */
  loadingModel: string;
  /** Wybrany model słabo tłumaczy na polski. */
  weakPolish: boolean;
  onSelectLlm: (id: string) => void;
  lowMemory: string | null;
  /** Nagranie po zatrzymaniu czeka w kolejce transkrypcji. */
  waitingInQueue: boolean;
  onOpenQueue: () => void;
};

const BIELIK_ID = "bielik-4.5b";

export type CaptionLine = { key: number; original: string | null; text: string; pending: boolean };

/**
 * Wiersze napisów. Tłumaczenie może objąć kilka kawałków: stoi wtedy w miejscu ostatniego,
 * a nad nim złączony oryginał wszystkich. Kawałek bez tłumaczenia pokazuje oryginał.
 */
export function captionLines(captions: LiveCaption[], translations: LiveTranslation[], translateTo: string): CaptionLine[] {
  const byLast = new Map<number, LiveTranslation>();
  const covered = new Set<number>();
  for (const tr of translations) {
    const last = tr.ids[tr.ids.length - 1];
    byLast.set(last, tr);
    for (const id of tr.ids) if (id !== last) covered.add(id);
  }
  const textOf = new Map(captions.map((c) => [c.id, c.text.trim()]));
  const lines: CaptionLine[] = [];
  for (const c of captions) {
    if (!translateTo || c.lang === translateTo) {
      lines.push({ key: c.id, original: null, text: c.text, pending: false });
      continue;
    }
    if (covered.has(c.id)) continue;
    const tr = byLast.get(c.id);
    if (tr) lines.push({ key: c.id, original: tr.ids.map((id) => textOf.get(id) ?? "").join(" ").trim(), text: tr.text, pending: false });
    else lines.push({ key: c.id, original: null, text: c.text, pending: true });
  }
  return lines;
}

function stored(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}
function store(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {
    // brak localStorage: wybór działa do zamknięcia aplikacji
  }
}

/** Ekran napisów na żywo: duży tekst z opóźnieniem kilku sekund, z tłumaczeniem albo bez. */
export function LiveScreen(p: Props) {
  const { t, lang } = useLanguage();
  const boxRef = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState<Size>(() => {
    const s = stored(SIZE_STORAGE_KEY);
    return s === "s" || s === "l" ? s : "m";
  });
  const [showOriginal, setShowOriginal] = useState(() => stored(ORIGINAL_STORAGE_KEY) !== "0");

  // Bielika polecamy tylko tam, gdzie się zmieści. Gdy jest już pobrany, ostrzeżenie dostaje przycisk, który go wybiera.
  const weakPolish = p.weakPolish && !p.recording && p.translateTo === "pl";
  const [bielik, setBielik] = useState<WhisperModelInfo | undefined>();
  useEffect(() => {
    if (!weakPolish) return;
    let alive = true;
    listLlmModels()
      .then((models) => models.find((m) => m.id === BIELIK_ID))
      .catch(() => undefined)
      .then((found) => {
        if (alive) setBielik(found);
      });
    return () => {
      alive = false;
    };
  }, [weakPolish]);
  const showWeakPolish = weakPolish && bielik !== undefined && bielik.fit !== "insufficient";

  const lines = captionLines(p.captions, p.translations, p.sessionTranslateTo);

  // Zawsze widać najnowszy tekst.
  useEffect(() => {
    const box = boxRef.current;
    if (box) box.scrollTop = box.scrollHeight;
  }, [p.captions, p.translations, size, showOriginal]);

  const last = p.captions[p.captions.length - 1];
  const lastTr = p.translations[p.translations.length - 1];
  const sec = (ms: number) => formatDecimal(ms / 1000, lang);
  const lagging = last !== undefined && last.processMs > last.audioMs;
  const spoken = (code: string) => languageName(code, lang);

  return (
    <>
      <header className="page__header">
        <div>
          <h1>{t("navLive")}</h1>
          <p>{t("liveSubtitle")}</p>
        </div>
        {p.canRecord && (
          <div className="page__actions">
            <RecordTimer startedAt={p.startedAt} />
            <RecordButton
              recording={p.recording}
              starting={p.starting}
              disabled={p.busy}
              onStart={p.onStart}
              onStop={p.onStop}
              startLabel={t("liveStart")}
            />
          </div>
        )}
      </header>

      {/* W trakcie nagrania nic tu nie można zmienić, więc miejsce dostają napisy. */}
      {!p.recording && (
        <section className="card toolbar toolbar--live" aria-label={t("liveOptions")}>
          <CaptureSource {...p.capture} />
          <label className="field" title={t("liveTranslateHint")}>
            <span className="field__label">{t("liveTranslateTo")}</span>
            <select className="select" value={p.translateTo} disabled={p.capture.disabled} onChange={(e) => p.onTranslateTo(e.target.value)}>
              <option value="">{t("liveTranslateOff")}</option>
              <option value="pl">polski</option>
              <option value="en">English</option>
              <option value="de">Deutsch</option>
            </select>
          </label>
        </section>
      )}

      {p.capture.mode === "mix" && !p.recording && <Notice>{t("mixHint")}</Notice>}
      {p.lowMemory && !p.recording && <Notice kind="warn">{p.lowMemory}</Notice>}
      {showWeakPolish && (
        <Notice
          kind="warn"
          action={
            bielik?.installed && (
              <button type="button" className="btn btn--sm" disabled={p.busy} onClick={() => p.onSelectLlm(BIELIK_ID)}>
                {t("useBielik")}
              </button>
            )
          }
        >
          {t("weakPolishModel")}
        </Notice>
      )}
      {p.recording && !p.active && <Notice>{t("liveNotActive")}</Notice>}
      {p.loadingModel && <Notice>{t("liveTranslateLoading").replace("{model}", () => p.loadingModel)}</Notice>}
      {p.fallback && (
        <Notice>
          {t(p.fallback.lowMemory ? "liveFallbackMemory" : p.fallback.ollamaOff ? "liveFallbackOllamaOff" : "liveFallbackMissing")
            .replace("{used}", () => p.fallback!.used)
            .replace("{wanted}", () => p.fallback!.wanted)}
        </Notice>
      )}
      {p.captureError && <Notice kind="error">{p.captureError}</Notice>}
      {p.error && <Notice kind="error">{t("liveError")}: {p.error}</Notice>}
      {p.translationError && <Notice kind="error">{t("liveTranslateError")}: {p.translationError}</Notice>}
      {p.waitingInQueue && !p.recording && (
        <Notice action={<button type="button" className="btn btn--sm" onClick={p.onOpenQueue}>{t("liveOpenQueue")}</button>}>
          {t("liveInQueue")}
        </Notice>
      )}

      <section className={`captions captions--${size}`} aria-label={t("liveOptionsText")} role="log" ref={boxRef} tabIndex={0}>
        <div className="captions__space" />
        {lines.map((l, i) => (
          <div
            key={l.key}
            className={`captions__line${l.pending ? " captions__line--pending" : ""}${i === lines.length - 1 ? " captions__line--last" : ""}`}
          >
            {showOriginal && l.original && <div className="captions__original">{l.original}</div>}
            <div className="captions__text">{l.text}</div>
          </div>
        ))}
        {lines.length === 0 && !(p.recording && p.active) && <div className="captions__empty">{t("liveEmpty")}</div>}
        {p.recording && p.active && !p.error && (
          <div className="captions__listening"><span /><span /><span />{t("liveWaiting")}</div>
        )}
      </section>

      <div className="captions-bar">
        <span>{t("liveSize")}</span>
        <Segmented
          label={t("liveSize")}
          value={size}
          onChange={(s) => {
            setSize(s);
            store(SIZE_STORAGE_KEY, s);
          }}
          options={[
            { value: "s", label: <span style={{ fontSize: 13 }}>A</span>, ariaLabel: t("liveSizeSmall") },
            { value: "m", label: <span style={{ fontSize: 16 }}>A</span>, ariaLabel: t("liveSizeMedium") },
            { value: "l", label: <span style={{ fontSize: 19 }}>A</span>, ariaLabel: t("liveSizeLarge") },
          ]}
        />
        <Switch
          label={t("liveShowOriginal")}
          checked={showOriginal}
          onChange={() => {
            store(ORIGINAL_STORAGE_KEY, showOriginal ? "0" : "1");
            setShowOriginal(!showOriginal);
          }}
        />
        <span className="toolbar__space" />
        {last && (
          <span
            className={lagging ? "captions-bar__state captions-bar__state--lagging" : "captions-bar__state"}
            title={t("liveChunkInfo").replace("{audio}", sec(last.audioMs)).replace("{proc}", sec(last.processMs))}
          >
            {lagging ? <Icon name="warn" size={16} /> : <span className="status-dot" />}
            {t(lagging ? "liveLagging" : "liveKeepsUp")} · {t("liveSpoken")}: {spoken(last.lang)} · {sec(last.processMs)} s
            {p.sessionTranslateTo && lastTr && ` · ${t("liveTranslateInfo").replace("{proc}", sec(lastTr.processMs))}`}
          </span>
        )}
      </div>
    </>
  );
}
