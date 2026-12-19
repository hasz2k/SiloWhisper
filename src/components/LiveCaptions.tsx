import { useEffect, useRef } from "react";
import type { LiveCaption, LiveFallback, LiveTranslation } from "../lib/tauri";
import { useLanguage } from "../LanguageContext";

interface Props {
  captions: LiveCaption[];
  error: string | null;
  /** Kod języka tłumaczenia; puste = bez tłumaczenia. */
  translateTo: string;
  translations: LiveTranslation[];
  translationError: string | null;
  /** Tłumaczy zapasowy model zamiast wybranego. */
  fallback: LiveFallback | null;
  /** Nazwa wczytywanego modelu tłumaczenia; puste = nic się nie wczytuje. */
  loadingModel: string;
}

/** Podgląd napisów na żywo w trakcie nagrywania, z czasem przepisania ostatniego kawałka. */
export function LiveCaptions({ captions, error, translateTo, translations, translationError, fallback, loadingModel }: Props) {
  const { t } = useLanguage();
  const boxRef = useRef<HTMLDivElement>(null);

  // Zawsze widać najnowszy tekst.
  useEffect(() => {
    const box = boxRef.current;
    if (box) box.scrollTop = box.scrollHeight;
  }, [captions, translations]);

  // Tłumaczenie należy do ostatniego id z listy; wcześniejsze kawałki z tej listy znikają (są w tym tekście).
  const translatedText = new Map<number, string>();
  const covered = new Set<number>();
  for (const tr of translations) {
    const last = tr.ids[tr.ids.length - 1];
    translatedText.set(last, tr.text);
    for (const id of tr.ids) if (id !== last) covered.add(id);
  }

  const last = captions[captions.length - 1];
  const lastTr = translations[translations.length - 1];
  const sec = (ms: number) => (ms / 1000).toFixed(1);
  const lagging = last !== undefined && last.processMs > last.audioMs;

  return (
    <div className="live" aria-live="polite">
      <div className="live__text" ref={boxRef}>
        {captions.length === 0 ? (
          <span className="live__waiting">{t("liveWaiting")}</span>
        ) : (
          captions.map((c) => {
            if (!translateTo || c.lang === translateTo) return <span key={c.id}>{c.text} </span>;
            if (covered.has(c.id)) return null;
            const tr = translatedText.get(c.id);
            return tr !== undefined ? (
              <span key={c.id}>{tr} </span>
            ) : (
              <span key={c.id} className="live__original">{c.text} </span>
            );
          })
        )}
      </div>
      {last && (
        <div className={lagging ? "live__info live__info--lagging" : "live__info"}>
          {t("liveChunkInfo").replace("{audio}", sec(last.audioMs)).replace("{proc}", sec(last.processMs))}
          {translateTo && lastTr && ` · ${t("liveTranslateInfo").replace("{proc}", sec(lastTr.processMs))}`}
        </div>
      )}
      {loadingModel && <div className="live__fallback">⏳ {t("liveTranslateLoading").replace("{model}", () => loadingModel)}</div>}
      {fallback && (
        <div className="live__fallback">
          ℹ {t(fallback.ollamaOff ? "liveFallbackOllamaOff" : "liveFallbackMissing")
            .replace("{used}", () => fallback.used)
            .replace("{wanted}", () => fallback.wanted)}
        </div>
      )}
      {error && <div className="live__error">⚠ {t("liveError")}: {error}</div>}
      {translationError && <div className="live__error">⚠ {t("liveTranslateError")}: {translationError}</div>}
    </div>
  );
}
