import { useEffect, useRef } from "react";
import type { LiveCaption } from "../lib/tauri";
import { useLanguage } from "../LanguageContext";

interface Props {
  captions: LiveCaption[];
  error: string | null;
}

/** Podgląd napisów na żywo w trakcie nagrywania, z czasem przepisania ostatniego kawałka. */
export function LiveCaptions({ captions, error }: Props) {
  const { t } = useLanguage();
  const boxRef = useRef<HTMLDivElement>(null);

  // Zawsze widać najnowszy tekst.
  useEffect(() => {
    const box = boxRef.current;
    if (box) box.scrollTop = box.scrollHeight;
  }, [captions]);

  const last = captions[captions.length - 1];
  const sec = (ms: number) => (ms / 1000).toFixed(1);
  const lagging = last !== undefined && last.processMs > last.audioMs;

  return (
    <div className="live" aria-live="polite">
      <div className="live__text" ref={boxRef}>
        {captions.length === 0 ? (
          <span className="live__waiting">{t("liveWaiting")}</span>
        ) : (
          captions.map((c, i) => <span key={i}>{c.text} </span>)
        )}
      </div>
      {last && (
        <div className={lagging ? "live__info live__info--lagging" : "live__info"}>
          {t("liveChunkInfo").replace("{audio}", sec(last.audioMs)).replace("{proc}", sec(last.processMs))}
        </div>
      )}
      {error && <div className="live__error">⚠ {t("liveError")}: {error}</div>}
    </div>
  );
}
