import { useCallback, useMemo, useRef, useState } from "react";
import { AutoSaver, type SaveState } from "./autosave";
import { plainText, sameContent } from "./editTranscript";
import { type HistoryEntry, historyUpdate, type TranscriptSegment } from "./tauri";

/** Transkrypcja pokazana w oknie. */
export type Transcript = {
  text: string;
  segments: TranscriptSegment[];
  speakerNames: Record<number, string>;
  /** Wynik sprzed poprawek; null, gdy nic nie poprawiono. */
  original: HistoryEntry["original"];
  /** Wpis w Historii; null, gdy nagranie nie jest zapisane. */
  historyId: number | null;
  /** Pozycja w kolejce, z której pochodzi. */
  queueId: number | null;
};

const EMPTY: Transcript = { text: "", segments: [], speakerNames: {}, original: null, historyId: null, queueId: null };
const MAX_UNDO = 100;

/** Otwarta transkrypcja z poprawkami, cofaniem i zapisem do Historii. `onChange` dostaje każdą zmianę użytkownika. */
export function useTranscript(onChange: (doc: Transcript) => void) {
  const [doc, setDoc] = useState(EMPTY);
  const [save, setSave] = useState<{ id: number; state: SaveState; error?: unknown } | null>(null);
  /** Rośnie, gdy treść zmieniła się inaczej niż przez pisanie: pole edycji zaczyna wtedy od nowa. */
  const [revision, setRevision] = useState(0);
  /** Zmienia się po cofnięciu, przywróceniu i wczytaniu: numery fragmentów mogły się przesunąć. `focus`: fragment do otwarcia. */
  const [epoch, setEpoch] = useState<{ n: number; focus: number | null }>({ n: 0, focus: null });
  /** Treść z chwili kliknięcia „Edytuj”, do której wraca „Anuluj”. */
  const [checkpoint, setCheckpoint] = useState<Pick<Transcript, "text" | "segments">>(EMPTY);
  const [canUndo, setCanUndo] = useState(false);
  // Bieżąca wersja poza stanem Reacta: zapis przy zamykaniu nie może czekać na przerysowanie.
  const current = useRef(EMPTY);
  const undoStack = useRef<Pick<Transcript, "text" | "segments">[]>([]);
  const lastKey = useRef<string | null>(null);
  const changed = useRef(onChange);
  changed.current = onChange;

  const saver = useMemo(
    () =>
      new AutoSaver<Transcript>(
        (id, d) => historyUpdate(id, { text: d.text, segments: d.segments, speaker_names: d.speakerNames }),
        (id, state, error) => setSave({ id, state, error })
      ),
    []
  );

  const actions = useMemo(() => {
    const show = (next: Transcript) => {
      current.current = next;
      setDoc(next);
    };
    const change = (next: Transcript) => {
      show(next);
      changed.current(next);
      if (next.historyId !== null) saver.schedule(next.historyId, next);
    };
    const reopen = (focus: number | null) => setEpoch((e) => ({ n: e.n + 1, focus }));
    const mark = () => setCheckpoint({ text: current.current.text, segments: current.current.segments });
    const resetUndo = () => {
      undoStack.current = [];
      lastKey.current = null;
      setCanUndo(false);
    };
    const setContent = (content: Pick<Transcript, "text" | "segments">) => {
      const d = current.current;
      const original = d.original ?? { text: d.text, segments: d.segments };
      // Ręczny powrót do dawnego tekstu to też oryginał, razem z dokładnymi czasami słów.
      if (sameContent(content.segments, original.segments)) change({ ...d, ...original, original: null });
      else change({ ...d, ...content, original });
    };
    const pushUndo = () => {
      const { text, segments } = current.current;
      undoStack.current = [...undoStack.current.slice(1 - MAX_UNDO), { text, segments }];
      setCanUndo(true);
    };
    return {
      load(next: Partial<Transcript>) {
        resetUndo();
        setSave(null);
        reopen(null);
        show({ ...EMPTY, ...next });
        mark();
      },
      clear() {
        this.load({});
      },
      /** Poprawka. Kolejne z tym samym `key` (pisanie w jednym polu) cofają się razem. */
      edit(fn: (segs: TranscriptSegment[]) => TranscriptSegment[], key: string | null = null) {
        const segments = fn(current.current.segments);
        if (segments === current.current.segments) return;
        if (key === null || key !== lastKey.current) pushUndo();
        lastKey.current = key;
        setContent({ text: plainText(segments), segments });
        if (key === null) setRevision((r) => r + 1);
      },
      undo() {
        const prev = undoStack.current.pop();
        if (!prev) return;
        lastKey.current = null;
        setCanUndo(undoStack.current.length > 0);
        const now = current.current.segments;
        const at = prev.segments.findIndex((s, i) => s !== now[i]);
        setContent(prev);
        // Otwiera cofnięty fragment, żeby było widać, co się zmieniło.
        reopen(at < 0 ? null : at);
      },
      restore() {
        const { original } = current.current;
        if (!original) return;
        pushUndo();
        lastKey.current = null;
        setContent(original);
        reopen(null);
      },
      /** Początek edycji: zapamiętuje, do czego wraca „Anuluj”. */
      begin() {
        // Edytor numeruje pola od nowa: pisanie sprzed „Gotowe” nie może się z nimi pomylić.
        lastKey.current = null;
        mark();
      },
      /** Odrzuca zmiany od `begin`. „Cofnij” potrafi je jeszcze przywrócić. */
      cancel(to: Pick<Transcript, "text" | "segments">) {
        if (to.segments === current.current.segments) return;
        pushUndo();
        lastKey.current = null;
        setContent(to);
        reopen(null);
      },
      /** Odrzuca pisanie w jednym polu (Escape), o ile było ostatnią zmianą. */
      discard(key: string) {
        if (key !== lastKey.current) return;
        const prev = undoStack.current.pop();
        lastKey.current = null;
        setCanUndo(undoStack.current.length > 0);
        if (prev) setContent(prev);
      },
      rename(id: number, name: string) {
        const d = current.current;
        change({ ...d, speakerNames: { ...d.speakerNames, [id]: name } });
      },
      /** Numer wpisu, gdy Historia zapisała nagranie już po pokazaniu wyniku. */
      attachHistory(queueId: number, historyId: number) {
        const d = current.current;
        if (d.queueId !== queueId) return;
        const next = { ...d, historyId };
        show(next);
        if (d.original) saver.schedule(historyId, next);
      },
    };
  }, [saver]);

  /** Zapisuje to, co czeka, także tekst z otwartego pola. false: zapis się nie udał. */
  const flush = useCallback(async () => {
    (document.activeElement as HTMLElement | null)?.blur?.();
    return saver.flush();
  }, [saver]);

  return { ...doc, ...actions, flush, revision, epoch, checkpoint, canUndo, save: save && save.id === doc.historyId ? save : null };
}
