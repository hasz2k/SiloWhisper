import { marked, type Token, type Tokens } from "marked";
import { AI_MARKER, aiNotice } from "./aiLabel.ts";

/** Dokument edytora (Tiptap): to samo, co zwraca `editor.getJSON()`. */
export type NoteNode = {
  type?: string;
  attrs?: Record<string, any>;
  content?: NoteNode[];
  marks?: { type: string; attrs?: Record<string, any> }[];
  text?: string;
};

type Mark = "bold" | "italic";

const ENTITIES: Record<string, string> = { amp: "&", lt: "<", gt: ">", quot: '"', "#39": "'", nbsp: "\u00a0" };
const plain = (s: string) => s.replace(/&(amp|lt|gt|quot|#39|nbsp);/g, (_, e) => ENTITIES[e]);

function inline(tokens: Token[] | undefined, marks: Mark[] = []): NoteNode[] {
  const text = (s: string): NoteNode[] =>
    plain(s)
      .split("\n")
      .flatMap((line, i) => [
        ...(i > 0 ? [{ type: "hardBreak" }] : []),
        ...(line ? [{ type: "text", text: line, ...(marks.length ? { marks: marks.map((type) => ({ type })) } : {}) }] : []),
      ]);
  const add = (mark: Mark) => (marks.includes(mark) ? marks : [...marks, mark]);
  return (tokens ?? []).flatMap((token): NoteNode[] => {
    const tk = token as Tokens.Generic;
    switch (tk.type) {
      case "strong":
        return inline(tk.tokens, add("bold"));
      case "em":
        return inline(tk.tokens, add("italic"));
      case "br":
        return [{ type: "hardBreak" }];
      case "checkbox":
        return text(tk.checked ? "[x] " : "[ ] ");
      case "link": {
        const label = inline(tk.tokens, marks);
        const same = tk.text === tk.href || `mailto:${tk.text}` === tk.href || `http://${tk.text}` === tk.href;
        return same ? label : [...label, ...text(` (${tk.href})`)];
      }
      case "html":
        return /^<br\s*\/?>$/i.test(tk.raw.trim()) ? [{ type: "hardBreak" }] : text(tk.raw);
      default:
        return tk.tokens ? inline(tk.tokens, marks) : text(String(tk.text ?? tk.raw ?? ""));
    }
  });
}

const paragraph = (content: NoteNode[]): NoteNode => (content.length ? { type: "paragraph", content } : { type: "paragraph" });

function blocks(tokens: Token[], topHeading: number): NoteNode[] {
  return tokens.flatMap((token): NoteNode[] => {
    const tk = token as Tokens.Generic;
    switch (tk.type) {
      case "space":
      case "hr":
      case "def":
        return [];
      case "heading": {
        const content = inline(tk.tokens);
        return content.length ? [{ type: "heading", attrs: { level: tk.depth <= topHeading ? 1 : 2 }, content }] : [];
      }
      case "list": {
        const items = (tk.items as Tokens.ListItem[]).map((item): NoteNode => {
          const content = blocks(item.tokens, topHeading);
          // Punkt listy musi zaczynać się od akapitu.
          if (content[0]?.type !== "paragraph") content.unshift({ type: "paragraph" });
          return { type: "listItem", content };
        });
        return tk.ordered
          ? [{ type: "orderedList", attrs: { start: Number(tk.start) || 1 }, content: items }]
          : [{ type: "bulletList", content: items }];
      }
      case "table": {
        // Notatka nie ma tabel: wiersz to akapit z komórkami oddzielonymi kreską.
        const row = (cells: Tokens.TableCell[], marks: Mark[]) =>
          paragraph(cells.flatMap((c, i) => [...(i > 0 ? [{ type: "text", text: " | " }] : []), ...inline(c.tokens, marks)]));
        return [row(tk.header, ["bold"]), ...(tk.rows as Tokens.TableCell[][]).map((r) => row(r, []))];
      }
      case "blockquote":
        return blocks(tk.tokens ?? [], topHeading);
      case "code":
        return [paragraph(inline([{ type: "text", raw: tk.text, text: tk.text } as Token]))];
      case "paragraph":
      case "text":
        return [paragraph(inline(tk.tokens ?? [token]))];
      default:
        return tk.raw?.trim() ? [paragraph(inline([{ type: "text", raw: tk.raw, text: tk.raw.trim() } as Token]))] : [];
    }
  });
}

/** Odpowiedź asystenta (Markdown) jako bloki edytora. To, czego notatka nie ma (tabele, kod), zostaje zwykłym tekstem. */
export function markdownToNote(md: string): NoteNode[] {
  const tokens = marked.lexer(md, { gfm: true, breaks: true });
  const depths = tokens.flatMap((tk) => (tk.type === "heading" ? [(tk as Tokens.Heading).depth] : []));
  return mergeCheckboxes(blocks(tokens, Math.min(...depths, 6)));
}

/** Pole zadania marked podaje jako osobny blok przed tekstem: łączy je z akapitem, który po nim stoi. */
function mergeCheckboxes(nodes: NoteNode[]): NoteNode[] {
  return nodes.map((node) => {
    if (!node.content) return node;
    const content = mergeCheckboxes(node.content);
    const [first, second] = content;
    const box = first?.type === "paragraph" && first.content?.length === 1 && /^\[[ x]\] ?$/.test(first.content[0].text ?? "");
    if (node.type !== "listItem" || !box || second?.type !== "paragraph") return { ...node, content };
    const mark = { type: "text", text: `${first.content![0].text!.trim()} ` };
    return { ...node, content: [paragraph([mark, ...(second.content ?? [])]), ...content.slice(2)] };
  });
}

/** Notatka bez żadnego widocznego znaku. */
export function isEmptyNote(node: NoteNode | null): boolean {
  if (!node) return true;
  return !node.text?.trim() && (node.content ?? []).every(isEmptyNote);
}

export type NoteRun = { text: string; bold: boolean; italic: boolean; underline: boolean };

/** Blok do eksportu, zgodny z `Block` w `note_export.rs`. */
export type NoteBlock = {
  kind: "heading" | "paragraph" | "item";
  level: number;
  number: number | null;
  list: number;
  runs: NoteRun[];
};

function runs(node: NoteNode): NoteRun[] {
  return (node.content ?? []).map((n) => {
    const has = (type: string) => !!n.marks?.some((m) => m.type === type);
    return { text: n.type === "hardBreak" ? "\n" : (n.text ?? ""), bold: has("bold"), italic: has("italic"), underline: has("underline") };
  });
}

export function noteBlocks(doc: NoteNode | null): NoteBlock[] {
  const out: NoteBlock[] = [];
  let lists = 0;
  const walk = (nodes: NoteNode[], depth: number) => {
    for (const node of nodes) {
      if (node.type === "heading") {
        out.push({ kind: "heading", level: node.attrs?.level === 1 ? 1 : 2, number: null, list: 0, runs: runs(node) });
      } else if (node.type === "bulletList" || node.type === "orderedList") {
        const ordered = node.type === "orderedList";
        const list = ordered ? ++lists : 0;
        (node.content ?? []).forEach((item, i) => {
          const [first, ...rest] = item.content ?? [];
          const number = ordered ? (Number(node.attrs?.start) || 1) + i : null;
          out.push({ kind: "item", level: depth, number, list, runs: first ? runs(first) : [] });
          walk(rest, depth + 1);
        });
      } else {
        out.push({ kind: "paragraph", level: depth, number: null, list: 0, runs: runs(node) });
      }
    }
  };
  walk(doc?.content ?? [], 0);
  return out;
}

/** Notatka jako zwykły tekst: akapity oddziela pusta linia, punkty listy stoją jeden pod drugim. */
export function noteText(doc: NoteNode | null): string {
  let text = "";
  let previous: NoteBlock | null = null;
  for (const b of noteBlocks(doc)) {
    const mark = b.kind === "item" ? (b.number === null ? "- " : `${b.number}. `) : "";
    const indent = "  ".repeat(b.kind === "heading" ? 0 : b.level);
    const line = b.runs.map((r) => r.text).join("").replace(/\n/g, `\n${indent}${" ".repeat(mark.length)}`);
    const inList = (x: NoteBlock) => x.kind === "item" || (x.kind === "paragraph" && x.level > 0);
    if (previous) text += inList(previous) && inList(b) ? "\n" : "\n\n";
    text += `${indent}${mark}${line}`.trimEnd();
    previous = b;
  }
  return text.trim();
}

/** Oznaczenie tekstu od AI na końcu PDF i DOCX (w TXT i schowku robi to `withAiLabel`). */
export function aiLabelBlocks(t: { aiGenerated: string }, model: string | null): NoteBlock[] {
  const line = (text: string): NoteBlock => ({
    kind: "paragraph",
    level: 0,
    number: null,
    list: 0,
    runs: [{ text, bold: false, italic: false, underline: false }],
  });
  return [line("---"), line(aiNotice(t, model)), line(AI_MARKER)];
}

/** Dopisuje model do listy tych, których tekst jest w notatce. Pusty napis: AI bez znanej nazwy modelu. */
export function addAiModel(current: string | null, model: string | null): string {
  const known = (current ?? "").split(", ").filter(Boolean);
  if (model && !known.includes(model)) known.push(model);
  return known.join(", ");
}
