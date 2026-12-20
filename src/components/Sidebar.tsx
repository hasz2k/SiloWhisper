import { getVersion } from "@tauri-apps/api/app";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useEffect, useState } from "react";
import { copyToClipboard, getDiagnosticLogs, type LicenseInfo, type ProStatus } from "../lib/tauri";
import { useLanguage } from "../LanguageContext";
import { Icon, type IconName, Logo } from "./Icon";
import { usesLabel } from "./ProUpsell";

export type View = "transcribe" | "live" | "history" | "settings";

type Props = {
  view: View;
  onView: (view: View) => void;
  /** Transkrypcja albo nagrywanie w toku: historia, ustawienia i licencja poczekają. */
  locked: boolean;
  recording: boolean;
  /** Napisy na żywo działają na tym systemie. */
  canLive: boolean;
  speechModel: string;
  /** `null`: brak modelu AI; "…": jeszcze sprawdzamy. */
  aiModel: string | null;
  license: LicenseInfo | null;
  proStatus: ProStatus | null;
  onLicense: () => void;
};

/** Pasek boczny: ekrany programu, używane modele i licencja. */
export function Sidebar(p: Props) {
  const { t } = useLanguage();
  const [version, setVersion] = useState("");
  const [logs, setLogs] = useState<"idle" | "copied" | "error">("idle");

  useEffect(() => {
    getVersion().then(setVersion).catch(() => {});
  }, []);

  async function copyLogs() {
    try {
      await copyToClipboard(await getDiagnosticLogs());
      setLogs("copied");
    } catch (e) {
      console.error("Błąd kopiowania logów:", e);
      setLogs("error");
    }
    setTimeout(() => setLogs("idle"), 2500);
  }

  const items: { view: View; icon: IconName; label: string; locked?: boolean }[] = [
    { view: "transcribe", icon: "file", label: t("navTranscribe") },
    ...(p.canLive ? [{ view: "live" as const, icon: "captions" as const, label: t("navLive") }] : []),
    { view: "history", icon: "clock", label: t("navHistory"), locked: p.locked },
    { view: "settings", icon: "sliders", label: t("settingsTitle"), locked: p.locked },
  ];
  const free = p.proStatus?.limits && !p.proStatus.pro;

  return (
    <aside className="sidebar">
      <div className="sidebar__brand">
        <Logo />
        <div>
          <div className="sidebar__name">{t("appTitle")}</div>
          {version && <div className="sidebar__version">Beta {version}</div>}
        </div>
      </div>

      <nav className="sidebar__nav" aria-label={t("navLabel")}>
        {items.map((it) => (
          <button
            key={it.view}
            type="button"
            className="nav"
            aria-current={p.view === it.view ? "page" : undefined}
            disabled={it.locked}
            title={it.locked ? t("navLocked") : undefined}
            onClick={() => p.onView(it.view)}
          >
            <Icon name={it.icon} size={20} />
            <span className="nav__label">{it.label}</span>
            {it.view === "live" && (p.recording ? <span className="rec-dot" /> : <span className="badge">{t("badgeTest")}</span>)}
          </button>
        ))}
      </nav>

      <div className="sidebar__space" />

      <section className="side-card" aria-label={t("navEngine")}>
        <div className="side-card__status"><span className="status-dot" />{t("navOffline")}</div>
        <div><div className="side-card__label">{t("navSpeech")}</div><strong>{p.speechModel}</strong></div>
        <div><div className="side-card__label">{t("aiTitle")}</div><strong>{p.aiModel ?? t("headerNoAi")}</strong></div>
      </section>

      <section className="side-card" aria-label={t("licenseTitle")}>
        <strong>{p.license ? t("licensePro") : t("licenseFree")}</strong>
        {free && p.proStatus && (
          <>
            <div className="side-card__row"><span>{t("freeBadgeSpeakers")}</span><strong>{usesLabel(t, p.proStatus.diarize_left)}</strong></div>
            <div className="side-card__row"><span>{t("freeBadgeAssistant")}</span><strong>{usesLabel(t, p.proStatus.summarize_left)}</strong></div>
          </>
        )}
        <button type="button" className="btn btn--sm" disabled={p.locked} title={free ? t("freeBadgeHint") : undefined} onClick={p.onLicense}>
          {p.license ? t("licenseTitle") : t("navEnterKey")}
        </button>
      </section>

      <div className="sidebar__tools">
        <button type="button" className="link" title={t("logsCopyTitle")} onClick={copyLogs}>
          {t(logs === "copied" ? "logsCopied" : logs === "error" ? "logsError" : "logsCopy")}
        </button>
        <button type="button" className="link" onClick={() => openUrl("https://github.com/hasz2k/SiloWhisper/issues/new/choose")}>
          {t("feedback")}
        </button>
      </div>
    </aside>
  );
}
