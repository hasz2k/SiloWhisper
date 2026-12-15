import { getVersion } from "@tauri-apps/api/app";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useEffect, useState } from "react";
import { copyToClipboard, getDiagnosticLogs } from "../lib/tauri";
import { useLanguage } from "../LanguageContext";

export function TesterTools() {
  const { t } = useLanguage();
  const [version, setVersion] = useState("0.1.1");
  const [status, setStatus] = useState<"idle" | "copied" | "error">("idle");

  useEffect(() => {
    getVersion().then(setVersion).catch(() => {});
  }, []);

  async function handleCopyLogs() {
    try {
      const report = await getDiagnosticLogs();
      await copyToClipboard(report);
      setStatus("copied");
      setTimeout(() => setStatus("idle"), 2500);
    } catch (e) {
      console.error("Błąd kopiowania logów:", e);
      setStatus("error");
      setTimeout(() => setStatus("idle"), 3000);
    }
  }

  function handleOpenFeedback() {
    openUrl("https://github.com/hasz2k/SiloWhisper/issues/new/choose");
  }

  const label = status === "copied" ? t("logsCopied") : status === "error" ? t("logsError") : t("logsCopy");

  return (
    <div className="tester-bar">
    <span className="version-badge">v{version}-beta</span>
    <button
    type="button"
    className="btn btn--sm"
    onClick={handleCopyLogs}
    title={t("logsCopyTitle")}
    >
    {label}
    </button>
    <button
    type="button"
    className="btn btn--sm"
    onClick={handleOpenFeedback}
    >
    {t("feedback")}
    </button>
    </div>
  );
}
