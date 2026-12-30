import { useEffect, useState } from "react";
import { check, Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useLanguage } from "../LanguageContext";

const RELEASES_URL = "https://github.com/hasz2k/SiloWhisper/releases/latest";

type Props = {
  /** Transkrypcja albo nagrywanie w toku: instalacja zablokowana. */
  busy: boolean;
  /** Instalacja kończy program: `install` rusza dopiero po zapisie zmian i ewentualnym pytaniu o notatkę. */
  onBeforeInstall: (install: () => void) => void;
  /** Zapis tego, co zmieniło się w trakcie pobierania. */
  onSave: () => Promise<boolean>;
};

/**
 * Sprawdza aktualizacje przy starcie (GitHub Releases, latest.json podpisany kluczem aktualizacji).
 * Bez internetu albo przy braku nowej wersji nic nie pokazuje.
 */
export function UpdateBanner({ busy, onBeforeInstall, onSave }: Props) {
  const { t } = useLanguage();
  const [update, setUpdate] = useState<Update | null>(null);
  const [hidden, setHidden] = useState(false);
  const [percent, setPercent] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [showNotes, setShowNotes] = useState(false);

  useEffect(() => {
    // Wersja z Microsoft Store: aktualizuje ją Sklep, a updater po stronie Rusta nie jest zarejestrowany.
    if (import.meta.env.VITE_STORE === "1") return;
    let alive = true;
    check()
      .then((u) => {
        if (alive && u) setUpdate(u);
      })
      .catch((e) => console.warn("[update] sprawdzenie nieudane:", e));
    return () => {
      alive = false;
    };
  }, []);

  if (!update || hidden) return null;

  async function install() {
    if (!update) return;
    setError(null);
    setPercent(0);
    let total = 0;
    let done = 0;
    try {
      await update.download((event) => {
        if (event.event === "Started") total = event.data.contentLength ?? 0;
        if (event.event === "Progress") {
          done += event.data.chunkLength;
          if (total > 0) setPercent(Math.min(100, Math.round((done * 100) / total)));
        }
      });
      // Na Windowsie program kończy się już w trakcie instalacji.
      if (!(await onSave())) throw new Error(t("saveError"));
      await update.install();
      await relaunch();
    } catch (e: any) {
      setPercent(null);
      setError(e?.message ?? String(e));
    }
  }

  return (
    <div className="update-banner" role="status">
      <strong>{t("updateAvailable").replace("{version}", update.version)}</strong>
      {percent !== null ? (
        <span>{t("updateDownloading").replace("{p}", String(percent))}</span>
      ) : (
        <>
          <button className="btn btn--sm btn--accent" onClick={() => onBeforeInstall(() => void install())} disabled={busy} title={busy ? t("updateBusy") : undefined}>
            {t("updateInstall")}
          </button>
          <button
            className="btn btn--sm"
            aria-expanded={showNotes}
            onClick={() => (update.body?.trim() ? setShowNotes((v) => !v) : openUrl(RELEASES_URL))}
          >
            {t("updateNotes")}
          </button>
          <button className="btn btn--sm" onClick={() => setHidden(true)}>
            {t("updateLater")}
          </button>
        </>
      )}
      {showNotes && update.body?.trim() && (
        <div className="update-banner__notes">
          {update.body.trim()}
          <div>
            <a
              href={RELEASES_URL}
              onClick={(e) => {
                e.preventDefault();
                openUrl(RELEASES_URL);
              }}
            >
              {t("updateReleasePage")}
            </a>
          </div>
        </div>
      )}
      {error && (
        <span className="update-banner__error">
          {t("updateFailed")} {error}
        </span>
      )}
    </div>
  );
}
