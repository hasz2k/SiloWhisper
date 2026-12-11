import { useLanguage } from "../LanguageContext";
import type { TranscriptSegment } from "../lib/tauri";

export type QueueStatus = "waiting" | "running" | "done" | "error" | "cancelled";

export type QueueItem = {
  id: number;
  path: string;
  name: string;
  status: QueueStatus;
  error?: string;
  text?: string;
  segments?: TranscriptSegment[];
};

type Props = {
  items: QueueItem[];
  selectedId: number | null;
  onSelect: (id: number) => void;
  onRemove: (id: number) => void;
  disabled: boolean;
};

export function QueueList({ items, selectedId, onSelect, onRemove, disabled }: Props) {
  const { t } = useLanguage();

  if (items.length === 0) return null;

  return (
    <>
      <div className="queue__title">{t("queueTitle")} ({items.length})</div>
      <ul className="queue">
        {items.map((item) => (
          <li
            key={item.id}
            className={`queue__item ${
              item.status === "done" ? " queue__item--clickable" : ""
            } ${item.id === selectedId ? " queue__item--selected" : ""}`}
            onClick={() => {
              if (item.status === "done") onSelect(item.id);
            }}
          >
            <span>{item.status === "waiting" ? "⏳" : item.status === "running" ? "🔄" : item.status === "done" ? "✅" : item.status === "error" ? "⚠" : "⏹"}</span>
            <span className="queue__name" title={item.path}>{item.name}</span>
            <span className="queue__status">
              {t(
                item.status === "waiting"
                  ? "queueStatusWaiting"
                  : item.status === "running"
                    ? "queueStatusRunning"
                    : item.status === "done"
                      ? "queueStatusDone"
                      : item.status === "error"
                        ? "queueStatusError"
                        : "queueStatusCancelled"
              )}
            </span>
            {item.error && <span className="queue__error" title={item.error}>{item.error}</span>}
            {item.status !== "running" && !disabled && (
              <button
                className="queue__remove"
                title={t("queueRemove")}
                aria-label={t("queueRemove")}
                onClick={(e) => {
                  e.stopPropagation();
                  onRemove(item.id);
                }}
              >
                ×
              </button>
            )}
          </li>
        ))}
      </ul>
    </>
  );
}
