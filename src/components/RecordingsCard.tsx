import { useEffect, useState } from "react";
import type { Lang } from "../i18n";
import { useLanguage } from "../LanguageContext";
import { recordingsDelete, type RecordingsInfo, recordingsInfo, recordingsOpen } from "../lib/tauri";
import { Notice } from "./controls";
import { formatGb } from "./ModelFit";

export function formatSize(bytes: number, lang: Lang): string {
  const gb = bytes / 1024 ** 3;
  return gb >= 1 ? formatGb(gb, lang) : `${Math.ceil(bytes / 1024 ** 2)} MB`;
}

/** Ustawienia: ile miejsca zajmują nagrania, otwarcie folderu i usuwanie. */
export function RecordingsCard({ busy }: { busy: boolean }) {
  const { t, lang } = useLanguage();
  const [info, setInfo] = useState<RecordingsInfo | null>(null);
  const [confirm, setConfirm] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function run(action: () => Promise<unknown>) {
    setError(null);
    try {
      await action();
      setInfo(await recordingsInfo());
    } catch (e: any) {
      setError(e?.message ?? String(e));
    }
  }
  useEffect(() => {
    void run(async () => {});
  }, [busy]);

  return (
    <section className="card settings__card" aria-labelledby="set-recordings">
      <h2 id="set-recordings">{t("recordingsTitle")}</h2>
      {info && <div>{t("recordingsSummary").replace("{n}", String(info.count)).replace("{size}", formatSize(info.bytes, lang))}</div>}
      <div className="field__row">
        <button type="button" className="btn" onClick={() => run(recordingsOpen)}>{t("recordingsOpen")}</button>
        {confirm && (
          <button type="button" className="btn btn--ghost" onClick={() => setConfirm(false)}>{t("historyCancel")}</button>
        )}
        <button
          type="button"
          className={confirm ? "btn btn--danger" : "btn btn--ghost"}
          disabled={busy || !info?.bytes}
          onClick={() => {
            if (confirm) void run(recordingsDelete);
            setConfirm(!confirm);
          }}
        >
          {t(confirm ? "recordingsConfirm" : "recordingsDelete")}
        </button>
      </div>
      {error && <Notice kind="error">{error}</Notice>}
      <div className="hint">{t("recordingsHint")}</div>
    </section>
  );
}
