import { type ReactNode, useState } from "react";
import type { SaveState } from "../lib/autosave";
import { copyToClipboard, type TranscriptSegment } from "../lib/tauri";
import { formatClock } from "../lib/time";
import { useLanguage } from "../LanguageContext";
import { Segmented } from "./controls";
import { Icon } from "./Icon";
import { isUndo, TranscriptEditor } from "./TranscriptEditor";

/** Poprawianie transkrypcji. */
export type TranscriptEditing = {
  /** Trwa transkrypcja lub nagrywanie. */
  locked: boolean;
  speakers: number[];
  original: TranscriptSegment[];
  revision: number;
  epoch: { n: number; focus: number | null };
  /** Od kliknięcia „Edytuj” coś się zmieniło. */
  changed: boolean;
  onBegin: () => void;
  onCancel: () => void;
  onDiscard: (key: string) => void;
  /** Tekst różni się od wyniku rozpoznawania. */
  edited: boolean;
  canUndo: boolean;
  /** Stan zapisu do Historii; null, gdy nic jeszcze nie zapisywano. */
  save: { state: SaveState; error?: unknown } | null;
  /** Nagranie ma wpis w Historii. */
  inHistory: boolean;
  onEdit: (fn: (segs: TranscriptSegment[]) => TranscriptSegment[], key?: string | null) => void;
  onUndo: () => void;
  onRestore: () => void;
  onRetry: () => void;
};

type Props = {
  /** Nazwa pliku, którego tekst widać. */
  name: string;
  text: string;
  segments: TranscriptSegment[];
  /** Nazwa mówcy po numerze (gdy było rozpoznawanie mówców). */
  speakerName?: (id: number) => string;
  editing: TranscriptEditing;
  onError: (message: string) => void;
  /** Eksport i asystent AI. */
  actions: ReactNode;
  /** Pola z nazwami mówców. */
  children?: ReactNode;
};

/** Kolory mówców; od siódmego mówcy zaczynają się od nowa. */
const SPEAKER_COLORS = ["#7fb0ff", "#fbbf24", "#5eead4", "#f0abfc", "#fda4af", "#a3e635"];
export const speakerColor = (id: number) => SPEAKER_COLORS[id % SPEAKER_COLORS.length];

/** Gotowy tekst: zwykły albo podzielony na fragmenty z czasem. */
export function TranscriptionView({ name, text, segments, speakerName, editing, onError, actions, children }: Props) {
  const { t } = useLanguage();
  const [view, setView] = useState<"text" | "time">("text");
  const [copied, setCopied] = useState(false);
  const [editMode, setEditMode] = useState(false);
  const [confirmCancel, setConfirmCancel] = useState(false);
  const [confirmRestore, setConfirmRestore] = useState(false);
  const editOpen = editMode && !editing.locked && segments.length > 0;
  const timed = (editOpen || view === "time") && segments.length > 0;
  /** Fragment wyczyszczony przez użytkownika nie pokazuje się poza edytorem. */
  const visible = segments.filter((s) => s.text.trim());
  const speakerOf = (s: TranscriptSegment) => (speakerName && typeof s.speaker === "number" ? speakerName(s.speaker) : null);

  async function copy() {
    const value = timed
      ? visible
          .map((s) => {
            const who = speakerOf(s);
            return `[${formatClock(s.start_ms)} → ${formatClock(s.end_ms)}] ${who ? `${who}: ` : ""}${s.text.trim()}`;
          })
          .join("\n")
      : text;
    try {
      await copyToClipboard(value);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch (e: any) {
      onError(e?.message ?? String(e));
    }
  }

  return (
    <section className="card transcript" aria-label={t("transcriptTitle")}>
      <div className="transcript__bar">
        <h2 className="transcript__name" title={name}>{name}</h2>
        {segments.length > 0 && !editOpen && (
          <Segmented
            label={t("transcriptView")}
            value={view}
            onChange={setView}
            options={[
              { value: "text", label: t("transcriptText") },
              { value: "time", label: t("transcriptTimed") },
            ]}
          />
        )}
        <span className="toolbar__space" />
        {editOpen && (
          <button
            type="button"
            className={confirmCancel && editing.changed ? "btn btn--danger" : "btn btn--ghost"}
            onClick={() => {
              if (editing.changed && !confirmCancel) {
                setConfirmCancel(true);
                return;
              }
              editing.onCancel();
              setConfirmCancel(false);
              setConfirmRestore(false);
              setEditMode(false);
            }}
          >
            {t(confirmCancel && editing.changed ? "editConfirmCancel" : "editCancel")}
          </button>
        )}
        {segments.length > 0 && (
          <button
            type="button"
            className="btn"
            aria-pressed={editOpen}
            disabled={editing.locked}
            onClick={() => {
              if (!editOpen) editing.onBegin();
              setEditMode(!editOpen);
              setConfirmCancel(false);
              setConfirmRestore(false);
            }}
          >
            <Icon name={editOpen ? "check" : "pencil"} size={16} />
            {t(editOpen ? "editDone" : "editStart")}
          </button>
        )}
        <button type="button" className="btn btn--ghost" onClick={copy}>
          <Icon name={copied ? "check" : "copy"} size={16} />
          {t(copied ? "aiCopied" : "aiCopy")}
        </button>
        {actions}
      </div>
      {(editOpen || editing.edited) && (
        <EditBar open={editOpen} editing={editing} confirm={confirmRestore} onConfirm={setConfirmRestore} />
      )}
      {children}
      <div
        className="transcript__body"
        tabIndex={0}
        onKeyDown={(e) => {
          if (!editOpen || !isUndo(e)) return;
          e.preventDefault();
          editing.onUndo();
        }}
      >
        {editOpen ? (
          <TranscriptEditor
            key={editing.epoch.n}
            focus={editing.epoch.focus}
            canUndo={editing.canUndo}
            onUndo={editing.onUndo}
            onDiscard={editing.onDiscard}
            segments={segments}
            original={editing.original}
            speakers={editing.speakers}
            speakerName={speakerName}
            revision={editing.revision}
            onEdit={editing.onEdit}
          />
        ) : timed
          ? visible.map((s, i) => {
              const who = speakerOf(s);
              return (
                <p key={i} className="transcript__segment">
                  <span className="transcript__time">{formatClock(s.start_ms)}</span>
                  <span>
                    {who && <strong style={{ color: speakerColor(s.speaker as number) }}>{who}: </strong>}
                    {s.text.trim()}
                  </span>
                </p>
              );
            })
          : text}
      </div>
    </section>
  );
}

type EditBarProps = {
  open: boolean;
  editing: TranscriptEditing;
  confirm: boolean;
  onConfirm: (value: boolean) => void;
};

/** Cofanie, powrót do oryginału i stan zapisu. Poza trybem edycji zostaje sam stan, gdy tekst jest poprawiony. */
function EditBar({ open, editing, confirm, onConfirm }: EditBarProps) {
  const { t } = useLanguage();
  const { save, inHistory, edited } = editing;
  const failed = save?.state === "error" || save?.state === "gone" || (!inHistory && edited);
  const status =
    save?.state === "error"
      ? `${t("editSaveError")}: ${(save.error as Error)?.message ?? String(save.error)}`
      : save?.state === "gone"
        ? t("editGone")
        : !inHistory
          ? edited ? t("editNotSaved") : t("editNoHistory")
          : save ? t(save.state === "saving" ? "editSaving" : "editSaved") : edited ? t("editEdited") : t("editHint");

  return (
    <div className="edit-bar">
      {open && (
        <>
          <button type="button" className="btn btn--ghost" disabled={!editing.canUndo} onClick={editing.onUndo}>
            {t("editUndo")}
          </button>
          <button
            type="button"
            className={confirm ? "btn btn--danger" : "btn btn--ghost"}
            disabled={!edited}
            onClick={() => {
              if (confirm) editing.onRestore();
              onConfirm(!confirm);
            }}
          >
            {t(confirm && edited ? "editConfirmRestore" : "editRestore")}
          </button>
          {confirm && edited && (
            <button type="button" className="btn btn--ghost" onClick={() => onConfirm(false)}>{t("historyCancel")}</button>
          )}
        </>
      )}
      <span className={failed ? "edit-bar__status edit-bar__status--warn" : "edit-bar__status"} role="status">{status}</span>
      {save?.state === "error" && (
        <button type="button" className="btn btn--ghost" onClick={editing.onRetry}>{t("editRetry")}</button>
      )}
    </div>
  );
}
