import { Component, lazy, type ReactNode, Suspense, useState } from "react";
import { aiNotice, withAiLabel } from "../lib/aiLabel";
import type { SaveState } from "../lib/autosave";
import { aiLabelBlocks, noteBlocks, type NoteNode, noteText } from "../lib/note";
import { copyToClipboard, exportNoteDocx, exportNotePdf, exportTxt } from "../lib/tauri";
import { useLanguage } from "../LanguageContext";
import { Notice } from "./controls";
import { Icon } from "./Icon";

const NoteEditor = lazy(() => import("./NoteEditor"));

type Props = {
  doc: NoteNode | null;
  aiModel: string | null;
  /** Zmienia się, gdy treść przyszła spoza edytora. */
  epoch: number;
  locked: boolean;
  unreadable: boolean;
  inHistory: boolean;
  save: { state: SaveState; error?: unknown } | null;
  /** Bazowa nazwa pliku do eksportu. */
  baseName: string;
  onChange: (doc: NoteNode, undoing: boolean) => void;
  onReady: (insert: ((blocks: NoteNode[]) => void) | null) => void;
  onRetry: () => void;
  onUnreadable: () => void;
};

type Format = "pdf" | "docx" | "txt";

/** Notatka przy nagraniu: jedna, zapisywana sama w Historii. */
export function NotePanel({ doc, aiModel, epoch, locked, unreadable, inHistory, save, baseName, onChange, onReady, onRetry, onUnreadable }: Props) {
  const { t } = useLanguage();
  const [copied, setCopied] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const texts = { aiGenerated: t("aiGenerated") };
  const labelled = () => (aiModel === null ? noteText(doc) : withAiLabel(noteText(doc), texts, aiModel));

  async function run(action: () => Promise<unknown>) {
    setError(null);
    try {
      await action();
    } catch (e: any) {
      setError(e?.message ?? String(e));
    }
  }

  const copy = () =>
    run(async () => {
      await copyToClipboard(labelled());
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    });

  const save_as = (format: Format) =>
    run(() => {
      const name = `${baseName}-${t("noteFileName")}.${format}`;
      if (format === "txt") return exportTxt(labelled(), name);
      const blocks = [...noteBlocks(doc), ...(aiModel === null ? [] : aiLabelBlocks(texts, aiModel))];
      return format === "pdf" ? exportNotePdf(blocks, name) : exportNoteDocx(blocks, name);
    });

  const status =
    save?.state === "error"
      ? `${t("noteSaveError")}: ${(save.error as Error)?.message ?? String(save.error)}`
      : save?.state === "gone"
        ? t("noteGone")
        : !inHistory
          ? doc ? t("noteNotSaved") : t("noteNoHistory")
          : save ? t(save.state === "saving" ? "editSaving" : "editSaved") : t("noteHint");
  const warn = save?.state === "error" || save?.state === "gone" || (!inHistory && !!doc);

  return (
    <section className="card note" id="note" aria-labelledby="note-title">
      <div className="note__bar">
        <h2 id="note-title"><Icon name="note" />{t("noteTitle")}</h2>
        <span className="toolbar__space" />
        {doc && !unreadable && (
          <>
            <button type="button" className="btn btn--ghost" onClick={copy}>
              <Icon name={copied ? "check" : "copy"} size={16} />
              {t(copied ? "aiCopied" : "aiCopy")}
            </button>
            {(["pdf", "docx", "txt"] as const).map((format) => (
              <button
                key={format}
                type="button"
                className="btn btn--ghost"
                aria-label={`${t("exportButton")} ${format.toUpperCase()}`}
                onClick={() => save_as(format)}
              >
                <Icon name="download" size={16} />
                {format.toUpperCase()}
              </button>
            ))}
          </>
        )}
      </div>
      {unreadable ? (
        <Notice kind="error">{t("noteEditorError")}</Notice>
      ) : (
        <EditorBoundary key={epoch} onError={onUnreadable}>
          <Suspense fallback={<div className="note__body" />}>
            <NoteEditor initial={doc} locked={locked} onChange={onChange} onReady={onReady} />
          </Suspense>
        </EditorBoundary>
      )}
      <div className="note__footer" hidden={unreadable}>
        <span className={warn ? "edit-bar__status edit-bar__status--warn" : "edit-bar__status"} role="status">{status}</span>
        {save?.state === "error" && (
          <button type="button" className="btn btn--ghost" onClick={onRetry}>{t("editRetry")}</button>
        )}
        {doc && aiModel !== null && <span className="hint">{aiNotice(texts, aiModel)}</span>}
      </div>
      {error && <Notice kind="error">{error}</Notice>}
    </section>
  );
}

/** Błąd edytora nie może zabrać ze sobą całego okna z transkrypcją. */
class EditorBoundary extends Component<{ onError: () => void; children: ReactNode }, { failed: boolean }> {
  state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  componentDidCatch() {
    this.props.onError();
  }
  render() {
    return this.state.failed ? null : this.props.children;
  }
}
