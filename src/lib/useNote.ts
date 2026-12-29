import { useMemo, useRef, useState } from "react";
import { AutoSaver, type SaveState } from "./autosave";
import { addAiModel, isEmptyNote, type NoteNode } from "./note";
import { noteGet, noteSave } from "./tauri";

export type NoteContent = {
  /** null: pusta notatka. */
  doc: NoteNode | null;
  /** Modele AI, których tekst jest w notatce; null, gdy pisał tylko użytkownik. */
  aiModel: string | null;
  /** Zapisu nie da się pokazać: notatka jest tylko do odczytu, żeby go nie nadpisać. */
  unreadable?: boolean;
};

type Note = NoteContent & { historyId: number | null; queueId: number | null };

const EMPTY: Note = { doc: null, aiModel: null, historyId: null, queueId: null };

/** Notatka z Historii. */
export async function loadNote(historyId: number): Promise<NoteContent> {
  const saved = await noteGet(historyId);
  if (!saved) return { doc: null, aiModel: null };
  try {
    return { doc: JSON.parse(saved.content) as NoteNode, aiModel: saved.ai_model };
  } catch {
    return { doc: null, aiModel: null, unreadable: true };
  }
}

/** Notatka otwartego nagrania, zapisywana sama. `onChange` dostaje każdą zmianę użytkownika. */
export function useNote(onChange: (note: Note) => void) {
  const [note, setNote] = useState(EMPTY);
  const [save, setSave] = useState<{ id: number; state: SaveState; error?: unknown } | null>(null);
  /** Rośnie, gdy treść przyszła spoza edytora: edytor zaczyna wtedy od nowa. */
  const [epoch, setEpoch] = useState(0);
  const [closed, setClosed] = useState(false);
  const current = useRef(EMPTY);
  /**
   * Oznaczenie AI z chwili wyczyszczenia notatki. Każde późniejsze „Cofnij” je przywraca, bo mogło przywrócić tekst AI:
   * lepiej oznaczyć za dużo niż zgubić oznaczenie.
   */
  const clearedAi = useRef<string | null>(null);
  const changed = useRef(onChange);
  changed.current = onChange;

  const saver = useMemo(
    () =>
      new AutoSaver<NoteContent>(
        (id, n) => noteSave(id, n.doc && { content: JSON.stringify(n.doc), ai_model: n.aiModel }),
        (id, state, error) => setSave({ id, state, error })
      ),
    []
  );

  const actions = useMemo(() => {
    const show = (next: Note) => {
      current.current = next;
      setNote(next);
    };
    const change = (next: Note) => {
      show(next);
      changed.current(next);
      if (next.historyId !== null) saver.schedule(next.historyId, next);
    };
    return {
      load(next: Partial<Note>) {
        clearedAi.current = null;
        setSave(null);
        setClosed(false);
        setEpoch((e) => e + 1);
        show({ ...EMPTY, ...next });
      },
      clear() {
        this.load({});
      },
      /** Zmiana w edytorze. `undoing`: zrobiło ją „Cofnij” albo „Ponów”. */
      edit(doc: NoteNode, undoing: boolean) {
        const n = current.current;
        if (n.unreadable) return;
        if (isEmptyNote(doc)) {
          clearedAi.current = n.aiModel ?? clearedAi.current;
          if (n.doc) change({ ...n, doc: null, aiModel: null });
          return;
        }
        const aiModel = n.aiModel ?? (undoing ? clearedAi.current : null);
        change({ ...n, doc, aiModel });
      },
      /** Dopisuje wynik asystenta na końcu. `insert` robi to w edytorze; gdy go nie ma, zmieniamy samą treść. */
      append(blocks: NoteNode[], model: string | null, insert: ((blocks: NoteNode[]) => void) | null) {
        if (current.current.unreadable) return;
        show({ ...current.current, aiModel: addAiModel(current.current.aiModel, model) });
        if (insert) {
          insert(blocks);
          return;
        }
        const n = current.current;
        change({ ...n, doc: { type: "doc", content: [...(n.doc?.content ?? []), ...blocks] } });
        setEpoch((e) => e + 1);
      },
      /** Edytor nie umie otworzyć tej treści. */
      markUnreadable() {
        show({ ...current.current, unreadable: true });
      },
      /** Numer wpisu, gdy Historia zapisała nagranie już po pokazaniu wyniku. */
      attachHistory(queueId: number, historyId: number) {
        const n = current.current;
        if (n.queueId !== queueId) return;
        show({ ...n, historyId });
        if (n.doc) saver.schedule(historyId, n);
      },
      /** Wpis usunięto z Historii (null: wszystkie). Zamyka jego notatkę. */
      forget(historyId: number | null) {
        const n = current.current;
        if (n.historyId === null || (historyId !== null && n.historyId !== historyId)) return;
        this.clear();
        setClosed(true);
      },
      flush: () => saver.flush(),
    };
  }, [saver]);

  return { ...note, ...actions, epoch, closed, save: save && save.id === note.historyId ? save : null };
}
