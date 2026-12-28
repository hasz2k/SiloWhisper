import { useEffect, useRef, useState } from "react";
import { useLanguage } from "../LanguageContext";
import { Icon } from "./Icon";

export type ExportFormat = "txt" | "docx" | "pdf" | "srt" | "vtt";
const FORMATS: ExportFormat[] = ["txt", "docx", "pdf", "srt", "vtt"];

type Props = {
  onExport: (format: ExportFormat) => void;
  /** Czy dopisywać statystyki spotkania do PDF i DOCX. */
  withStats: boolean;
  onWithStatsChange: (value: boolean) => void;
};

/** Przycisk „Eksport” z listą formatów i przełącznikiem statystyk. */
export function ExportMenu({ onExport, withStats, onWithStatsChange }: Props) {
  const { t } = useLanguage();
  const [open, setOpen] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);
  const buttonRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!open) return;
    rootRef.current?.querySelector<HTMLButtonElement>("[role=menuitem]")?.focus();
    const outside = (e: MouseEvent) => {
      if (!rootRef.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", outside);
    return () => document.removeEventListener("mousedown", outside);
  }, [open]);

  function onKeyDown(e: React.KeyboardEvent) {
    if (!open) return;
    if (e.key === "Escape") {
      setOpen(false);
      buttonRef.current?.focus();
    } else if (e.key === "Tab") {
      setOpen(false);
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const items = [...(rootRef.current?.querySelectorAll<HTMLButtonElement>("[role^=menuitem]") ?? [])];
      const at = items.indexOf(document.activeElement as HTMLButtonElement);
      items[(at + (e.key === "ArrowDown" ? 1 : -1) + items.length) % items.length]?.focus();
    }
  }

  return (
    <div className="menu" ref={rootRef} onKeyDown={onKeyDown}>
      <button type="button" ref={buttonRef} className="btn" aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen(!open)}>
        <Icon name="download" size={16} />
        {t("exportButton")}
        <Icon name="chevron" size={14} />
      </button>
      {open && (
        <div className="menu__list" role="menu" aria-label={t("exportButton")}>
          {FORMATS.map((f) => (
            <button
              key={f}
              type="button"
              role="menuitem"
              onClick={() => {
                setOpen(false);
                buttonRef.current?.focus();
                onExport(f);
              }}
            >
              <strong>{f.toUpperCase()}</strong>
              <span>{t(f === "srt" || f === "vtt" ? "exportSubtitles" : f === "txt" ? "exportPlain" : "exportDocument")}</span>
            </button>
          ))}
          <button
            type="button"
            role="menuitemcheckbox"
            aria-checked={withStats}
            className="menu__check"
            onClick={() => onWithStatsChange(!withStats)}
          >
            <strong aria-hidden="true">{withStats ? "☑" : "☐"}</strong>
            <span>{t("exportWithStats")}</span>
          </button>
        </div>
      )}
    </div>
  );
}
