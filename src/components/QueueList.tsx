import type { NoteContent } from "../lib/useNote";
import { useLanguage } from "../LanguageContext";
import type { HistoryEntry, TranscriptSegment } from "../lib/tauri";
import type { TranslationKey } from "../i18n";
import { formatClock } from "../lib/time";
import { Icon, type IconName } from "./Icon";

export type QueueStatus = "waiting" | "running" | "done" | "error" | "cancelled";

export type QueueItem = {
  id: number;
  path: string;
  name: string;
  status: QueueStatus;
  error?: string;
  text?: string;
  segments?: TranscriptSegment[];
  /** Język nagrania: wybrany albo wykryty. */
  language?: string;
  /** Nazwy mówców, wynik sprzed poprawek i wpis w Historii. */
  speakerNames?: Record<number, string>;
  original?: HistoryEntry["original"];
  historyId?: number | null;
  /** Notatka nagrania spoza Historii; zapisana jest w bazie, przy wpisie. */
  note?: NoteContent;
};

type Props = {
  items: QueueItem[];
  selectedId: number | null;
  onSelect: (id: number) => void;
  onRemove: (id: number) => void;
  disabled: boolean;
  /** Postęp pliku w trakcie (0–100) i nazwa etapu. */
  progress: number;
  stageLabel: string;
  onCancel: () => void;
};

const STATUS: Record<QueueStatus, { icon: IconName; label: TranslationKey }> = {
  waiting: { icon: "clock", label: "queueStatusWaiting" },
  running: { icon: "spinner", label: "queueStatusRunning" },
  done: { icon: "check", label: "queueStatusDone" },
  error: { icon: "warn", label: "queueStatusError" },
  cancelled: { icon: "stop", label: "queueStatusCancelled" },
};

export function QueueList({ items, selectedId, onSelect, onRemove, disabled, progress, stageLabel, onCancel }: Props) {
  const { t } = useLanguage();

  if (items.length === 0) return null;
  const percent = Math.round(Math.max(0, Math.min(100, progress)));

  return (
    <section className="card queue" aria-label={t("queueTitle")}>
      <ul>
        {items.map((item) => {
          const running = item.status === "running";
          const length = item.segments?.[item.segments.length - 1]?.end_ms;
          return (
            <li
              key={item.id}
              className={`queue__item queue__item--${item.status}${item.id === selectedId ? " queue__item--selected" : ""}`}
            >
              <div className="queue__row">
                <Icon name={STATUS[item.status].icon} size={20} className="queue__icon" />
                {item.status === "done" ? (
                  <button type="button" className="queue__name" title={item.path} disabled={disabled} onClick={() => onSelect(item.id)}>{item.name}</button>
                ) : (
                  <span className="queue__name" title={item.path}>{item.name}</span>
                )}
                {length !== undefined && <span className="queue__length">{formatClock(length)}</span>}
                <span className={`badge badge--${item.status}`}>
                  {running ? `${stageLabel} · ${percent}%` : t(STATUS[item.status].label)}
                </span>
                {running ? (
                  <button type="button" className="icon-btn" title={t("cancel")} aria-label={t("cancel")} onClick={onCancel}>
                    <Icon name="stop" size={16} />
                  </button>
                ) : (
                  <button
                    type="button"
                    className="icon-btn"
                    title={t("queueRemove")}
                    aria-label={`${t("queueRemove")}: ${item.name}`}
                    disabled={disabled}
                    onClick={() => onRemove(item.id)}
                  >
                    <Icon name="x" />
                  </button>
                )}
              </div>
              {running && (
                <div className="progress" role="progressbar" aria-label={stageLabel} aria-valuemin={0} aria-valuemax={100} aria-valuenow={percent}>
                  <div className="progress__fill" style={{ width: `${percent}%` }} />
                </div>
              )}
              {item.error && <div className="queue__error">{item.error}</div>}
            </li>
          );
        })}
      </ul>
    </section>
  );
}
