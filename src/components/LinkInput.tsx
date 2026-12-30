import { type FormEvent, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import type { TranslationKey } from "../i18n";
import { useLanguage } from "../LanguageContext";
import { cancelLinkDownload, downloadLink, type LinkProgress } from "../lib/tauri";
import { Notice } from "./controls";
import { formatSize } from "./RecordingsCard";

/** Kody z src-tauri/src/commands/link.rs. */
const linkErrors: Record<string, TranslationKey> = {
  "link-bad-url": "linkBadUrl",
  "link-not-media": "linkNotMedia",
  "link-too-large": "linkTooLarge",
};

/** Pole na bezpośredni adres pliku: pobiera go i oddaje ścieżkę do kolejki. */
export function LinkInput({ onDownloaded, disabled }: { onDownloaded: (path: string) => void; disabled?: boolean }) {
  const { t, lang } = useLanguage();
  const [url, setUrl] = useState("");
  const [progress, setProgress] = useState<LinkProgress | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    // Spóźnione zdarzenie nie może wznowić paska po zakończeniu.
    const unlisten = listen<LinkProgress>("link-download-progress", (e) => setProgress((p) => p && e.payload));
    return () => {
      void unlisten.then((fn) => fn());
    };
  }, []);

  async function handleSubmit(e: FormEvent) {
    e.preventDefault();
    setError(null);
    setProgress({ bytes: 0, percent: null });
    try {
      onDownloaded(await downloadLink(url));
      setUrl("");
    } catch (err: any) {
      const code = err?.message ?? String(err);
      if (code !== "link-cancelled") setError(code in linkErrors ? t(linkErrors[code]) : t("linkFailed").replace("{e}", () => code));
    } finally {
      setProgress(null);
    }
  }

  return (
    <form className="link-input" onSubmit={handleSubmit}>
      <input
        className="input"
        type="text"
        inputMode="url"
        aria-label={t("linkLabel")}
        title={t("linkLabel")}
        placeholder={t("linkPlaceholder")}
        value={url}
        disabled={disabled || progress !== null}
        onChange={(e) => setUrl(e.target.value)}
      />
      {progress ? (
        <button type="button" className="btn btn--ghost" onClick={() => cancelLinkDownload()}>{t("historyCancel")}</button>
      ) : (
        <button type="submit" className="btn btn--ghost" disabled={disabled || !url.trim()}>{t("linkDownload")}</button>
      )}
      {progress && (
        <Notice>{t("linkProgress").replace("{p}", progress.percent === null ? formatSize(progress.bytes, lang) : `${progress.percent}%`)}</Notice>
      )}
      {error && <Notice kind="error">{error}</Notice>}
    </form>
  );
}
