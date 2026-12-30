import { useEffect, useState } from "react";
import { getSchema } from "@tiptap/core";
import { type Editor, EditorContent, useEditor, useEditorState } from "@tiptap/react";
import StarterKit from "@tiptap/starter-kit";
import { isEmptyNote, type NoteNode } from "../lib/note";
import { useLanguage } from "../LanguageContext";
import { Icon, type IconName } from "./Icon";

/** Tylko formatowanie, które umie eksport. Wklejony tekst traci resztę, a obrazy i linki nie są pobierane. */
const EXTENSIONS = [
  StarterKit.configure({
    heading: { levels: [1, 2] },
    blockquote: false,
    code: false,
    codeBlock: false,
    horizontalRule: false,
    link: false,
    strike: false,
    trailingNode: false,
  }),
];

/** Rzuca błąd, gdy zapis nie pasuje do edytora: sam Tiptap pokazałby pustą notatkę i kolejny zapis skasowałby starą. */
function checked(doc: NoteNode | null): NoteNode | null {
  if (doc) getSchema(EXTENSIONS).nodeFromJSON(doc).check();
  return doc;
}

type Props = {
  /** Treść początkowa; późniejsze zmiany robi sam edytor. */
  initial: NoteNode | null;
  locked: boolean;
  onChange: (doc: NoteNode, undoing: boolean) => void;
  /** Podaje funkcję dopisującą bloki na końcu, a przy odłączeniu null. */
  onReady: (insert: ((blocks: NoteNode[]) => void) | null) => void;
};

export default function NoteEditor({ initial, locked, onChange, onReady }: Props) {
  const { t } = useLanguage();
  const [content] = useState(() => checked(initial));
  const editor = useEditor({
    extensions: EXTENSIONS,
    content: content ?? "",
    injectCSS: false,
    editable: !locked,
    editorProps: {
      attributes: { class: "note__text", role: "textbox", "aria-multiline": "true", "aria-label": t("noteTitle") },
    },
    onUpdate: ({ editor, transaction }) => onChange(editor.getJSON() as NoteNode, transaction.getMeta("history$") !== undefined),
  });

  useEffect(() => {
    editor.setEditable(!locked, false);
  }, [editor, locked]);

  useEffect(() => {
    onReady((blocks) => {
      const empty = isEmptyNote(editor.getJSON() as NoteNode);
      const { size } = editor.state.doc.content;
      editor
        .chain()
        .insertContentAt(empty ? { from: 0, to: size } : size, blocks as any)
        .setTextSelection(Number.MAX_SAFE_INTEGER)
        .scrollIntoView()
        .run();
      editor.view.focus();
    });
    return () => onReady(null);
  }, [editor, onReady]);

  return (
    <>
      <Toolbar editor={editor} locked={locked} />
      <EditorContent editor={editor} className="note__body" />
    </>
  );
}

function Toolbar({ editor, locked }: { editor: Editor; locked: boolean }) {
  const { t } = useLanguage();
  const on = useEditorState({
    editor,
    selector: ({ editor: e }) => ({
      h1: e.isActive("heading", { level: 1 }),
      h2: e.isActive("heading", { level: 2 }),
      bold: e.isActive("bold"),
      italic: e.isActive("italic"),
      underline: e.isActive("underline"),
      bullets: e.isActive("bulletList"),
      numbers: e.isActive("orderedList"),
      undo: e.can().undo(),
      redo: e.can().redo(),
    }),
  });
  const cmd = () => {
    // Nie `chain().focus()`: w WebKicie stawia ono kursor na początku notatki, gdy fokus miał przycisk (klawiatura).
    editor.view.focus();
    return editor.chain();
  };
  const button = (label: string, action: () => void, face: React.ReactNode, pressed?: boolean, enabled = true) => (
    <button
      type="button"
      className="btn btn--ghost note__tool"
      title={label}
      aria-label={label}
      aria-pressed={pressed}
      disabled={locked || !enabled}
      // Kliknięcie nie zabiera zaznaczenia z notatki.
      onMouseDown={(e) => e.preventDefault()}
      onClick={action}
    >
      {face}
    </button>
  );
  const icon = (name: IconName) => <Icon name={name} size={16} />;
  return (
    <div className="note__tools" role="toolbar" aria-label={t("noteFormatting")}>
      {button(t("noteHeading1"), () => cmd().toggleHeading({ level: 1 }).run(), "H1", on.h1)}
      {button(t("noteHeading2"), () => cmd().toggleHeading({ level: 2 }).run(), "H2", on.h2)}
      <span className="note__gap" />
      {button(t("noteBold"), () => cmd().toggleBold().run(), <b>B</b>, on.bold)}
      {button(t("noteItalic"), () => cmd().toggleItalic().run(), <i>I</i>, on.italic)}
      {button(t("noteUnderline"), () => cmd().toggleUnderline().run(), <u>U</u>, on.underline)}
      <span className="note__gap" />
      {button(t("noteBullets"), () => cmd().toggleBulletList().run(), icon("bullets"), on.bullets)}
      {button(t("noteNumbers"), () => cmd().toggleOrderedList().run(), icon("numbers"), on.numbers)}
      <span className="note__gap" />
      {button(t("editUndo"), () => cmd().undo().run(), icon("undo"), undefined, on.undo)}
      {button(t("noteRedo"), () => cmd().redo().run(), icon("redo"), undefined, on.redo)}
    </div>
  );
}
