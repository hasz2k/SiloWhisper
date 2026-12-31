import { type KeyboardEvent, memo, type MouseEvent, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useLanguage } from "../LanguageContext";
import { mergeWithNext, setSegmentSpeaker, setSegmentText, splitSegment } from "../lib/editTranscript";
import type { TranscriptSegment } from "../lib/tauri";
import { formatClock } from "../lib/time";
import { Icon } from "./Icon";
import { speakerColor } from "./TranscriptionView";

type Props = {
  segments: TranscriptSegment[];
  /** Fragmenty sprzed poprawek; puste, gdy ich nie było. */
  original: TranscriptSegment[];
  /** Mówcy do wyboru; pusta lista, gdy ich nie rozpoznawano. */
  speakers: number[];
  speakerName?: (id: number) => string;
  revision: number;
  /** Fragment otwarty od razu (po cofnięciu). */
  focus: number | null;
  canUndo: boolean;
  onUndo: () => void;
  onDiscard: (key: string) => void;
  onEdit: (fn: (segs: TranscriptSegment[]) => TranscriptSegment[], key?: string | null) => void;
  /** Odsłuch od podanej chwili; brak, gdy nie ma nagrania. */
  onPlay?: (ms: number) => void;
};

/** Otwarty fragment, miejsce kursora (null: koniec) i numer otwarcia, żeby pisanie cofało się w całości. */
type Active = { index: number; caret: number | null; session: number };

const COMMIT_DELAY_MS = 400;

/** Ctrl+Z, na Macu Cmd+Z. */
export const isUndo = (e: KeyboardEvent) => (e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "z";

/** Fragmenty transkrypcji do poprawiania. Kliknięty zamienia się w pole tekstowe. */
export function TranscriptEditor({ segments, original, speakers, speakerName, revision, focus, canUndo, onUndo, onDiscard, onEdit, onPlay }: Props) {
  const { t } = useLanguage();
  const [active, setActive] = useState<Active | null>(focus === null ? null : { index: focus, caret: null, session: 0 });
  const session = useRef(0);

  const edit = useRef(onEdit);
  edit.current = onEdit;
  const discard = useRef(onDiscard);
  discard.current = onDiscard;
  const before = useRef(original);
  before.current = original;
  const actions = useMemo(() => {
    const open = (index: number, caret: number | null) => setActive({ index, caret, session: ++session.current });
    return {
      open,
      close: () => setActive(null),
      discard: (id: number) => {
        discard.current(`text:${id}`);
        setActive(null);
      },
      text: (i: number, value: string, id: number) => edit.current((s) => setSegmentText(s, i, value), `text:${id}`),
      speaker: (i: number, id: number) => edit.current((s) => setSegmentSpeaker(s, i, id, before.current)),
      split: (i: number, value: string, offset: number) =>
        edit.current((s) => {
          const next = splitSegment(s, i, value, offset);
          if (next !== s) open(i + 1, 0);
          return next;
        }),
      merge: (i: number) =>
        edit.current((s) => {
          open(i, s[i].text.length);
          return mergeWithNext(s, i);
        }),
    };
  }, []);

  return (
    <>
      {segments.map((s, i) =>
        active?.index === i ? (
          <ActiveRow
            key={`${i}:${revision}:${active.session}`}
            segment={s}
            index={i}
            last={i === segments.length - 1}
            active={active}
            speakers={speakers}
            speakerName={speakerName}
            actions={actions}
            canUndo={canUndo}
            onUndo={onUndo}
            onPlay={onPlay}
          />
        ) : (
          <Row
            key={i}
            segment={s}
            index={i}
            who={speakerName && typeof s.speaker === "number" ? speakerName(s.speaker) : null}
            emptyLabel={t("editEmpty")}
            onOpen={actions.open}
          />
        )
      )}
    </>
  );
}

type RowProps = {
  segment: TranscriptSegment;
  index: number;
  who: string | null;
  emptyLabel: string;
  onOpen: (index: number, caret: number | null) => void;
};

const Row = memo(function Row({ segment, index, who, emptyLabel, onOpen }: RowProps) {
  const text = segment.text.trim();
  const textRef = useRef<HTMLSpanElement>(null);

  function click(e: MouseEvent) {
    // Kursor ląduje tam, gdzie użytkownik kliknął.
    const range = document.caretRangeFromPoint?.(e.clientX, e.clientY);
    onOpen(index, range && textRef.current?.contains(range.startContainer) ? range.startOffset : null);
  }

  return (
    <div
      className="transcript__segment transcript__segment--edit"
      role="button"
      tabIndex={0}
      onClick={click}
      onKeyDown={(e) => {
        if (e.key !== "Enter" && e.key !== " ") return;
        e.preventDefault();
        onOpen(index, null);
      }}
    >
      <span className="transcript__time">{formatClock(segment.start_ms)}</span>
      <span>
        {who && <strong style={{ color: speakerColor(segment.speaker as number) }}>{who}: </strong>}
        {text ? <span ref={textRef}>{text}</span> : <em className="hint">{emptyLabel}</em>}
      </span>
    </div>
  );
});

type ActiveRowProps = {
  segment: TranscriptSegment;
  index: number;
  last: boolean;
  active: Active;
  speakers: number[];
  speakerName?: (id: number) => string;
  canUndo: boolean;
  onUndo: () => void;
  onPlay?: (ms: number) => void;
  actions: {
    open: (index: number, caret: number | null) => void;
    close: () => void;
    discard: (session: number) => void;
    text: (i: number, value: string, session: number) => void;
    speaker: (i: number, id: number) => void;
    split: (i: number, value: string, offset: number) => void;
    merge: (i: number) => void;
  };
};

function ActiveRow({ segment, index, last, active, speakers, speakerName, canUndo, onUndo, onPlay, actions }: ActiveRowProps) {
  const { t } = useLanguage();
  const [draft, setDraft] = useState(segment.text.trim());
  const area = useRef<HTMLTextAreaElement>(null);
  /** Tekst z chwili otwarcia: gdy pole znowu go ma, Ctrl+Z cofa podział, łączenie i mówcę. */
  const opened = useRef(segment.text.trim());
  const discarded = useRef(false);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  useEffect(() => {
    const el = area.current;
    if (!el) return;
    const at = active.caret ?? el.value.length;
    el.focus();
    el.setSelectionRange(at, at);
    return () => clearTimeout(timer.current);
  }, []);

  useLayoutEffect(() => {
    const el = area.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${el.scrollHeight}px`;
  }, [draft]);

  function commit(value = draft) {
    clearTimeout(timer.current);
    if (discarded.current) return;
    actions.text(index, value, active.session);
  }

  function type(value: string) {
    setDraft(value);
    clearTimeout(timer.current);
    timer.current = setTimeout(() => commit(value), COMMIT_DELAY_MS);
  }

  function onKeyDown(e: KeyboardEvent) {
    if (e.nativeEvent.isComposing) return;
    if (e.key === "Escape") {
      e.preventDefault();
      // Pole znika z fokusem: spóźnione zdarzenie blur nie może zapisać odrzuconego tekstu.
      clearTimeout(timer.current);
      discarded.current = true;
      actions.discard(active.session);
    } else if (isUndo(e)) {
      e.stopPropagation();
      if (draft !== opened.current) return; // cofanie pisania robi samo pole
      e.preventDefault();
      commit();
      onUndo();
    } else if (e.key === "Enter") {
      // Fragment to jeden akapit: Enter przechodzi do następnego.
      e.preventDefault();
      commit();
      if (last) actions.close();
      else actions.open(index + 1, null);
    }
  }

  // Przyciski nie zabierają fokusu, więc pole pamięta miejsce kursora.
  const keepFocus = (e: MouseEvent) => e.preventDefault();

  return (
    <div className="transcript__segment transcript__segment--active">
      <span className="transcript__time">{formatClock(segment.start_ms)}</span>
      <div className="transcript__edit">
        <textarea
          ref={area}
          className="input"
          rows={1}
          aria-label={t("editFragment").replace("{time}", formatClock(segment.start_ms))}
          value={draft}
          onChange={(e) => type(e.target.value)}
          onBlur={() => commit()}
          onKeyDown={onKeyDown}
        />
        <div className="transcript__tools">
          {onPlay && (
            <button type="button" className="btn btn--ghost" onMouseDown={keepFocus} onClick={() => onPlay(segment.start_ms)}>
              <Icon name="play" size={14} />
              {t("playerFragment")}
            </button>
          )}
          {speakers.length > 0 && (
            <select
              className="input"
              aria-label={t("editSpeaker")}
              value={segment.speaker ?? ""}
              onChange={(e) => {
                commit();
                actions.speaker(index, Number(e.target.value));
              }}
            >
              {typeof segment.speaker !== "number" && <option value="" disabled>{t("editSpeaker")}</option>}
              {speakers.map((id) => <option key={id} value={id}>{speakerName?.(id) ?? id + 1}</option>)}
            </select>
          )}
          <button
            type="button"
            className="btn btn--ghost"
            onMouseDown={keepFocus}
            onClick={() => {
              const at = area.current?.selectionStart ?? 0;
              commit();
              actions.split(index, draft, at);
            }}
          >
            {t("editSplit")}
          </button>
          <button
            type="button"
            className="btn btn--ghost"
            disabled={last}
            onMouseDown={keepFocus}
            onClick={() => {
              commit();
              actions.merge(index);
            }}
          >
            {t("editMerge")}
          </button>
          <button
            type="button"
            className="btn btn--ghost"
            disabled={!canUndo && draft === segment.text.trim()}
            onMouseDown={keepFocus}
            onClick={() => {
              commit();
              onUndo();
            }}
          >
            {t("editUndo")}
          </button>
        </div>
      </div>
    </div>
  );
}
