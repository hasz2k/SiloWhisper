// Sprawdza zamianę odpowiedzi asystenta na notatkę oraz tekst i bloki do eksportu.
// Uruchom: node scripts/check-note.ts
import assert from "node:assert/strict";
import { translations } from "../src/i18n.ts";
import { AI_MARKER } from "../src/lib/aiLabel.ts";
import { addAiModel, aiLabelBlocks, isEmptyNote, markdownToNote, noteBlocks, type NoteNode, noteText } from "../src/lib/note.ts";

const doc = (md: string): NoteNode => ({ type: "doc", content: markdownToNote(md) });
const text = (md: string) => noteText(doc(md));

assert.equal(
  text("## Główne tematy\n\n- **Budżet:** 15 000 zł\n- Termin: *15 stycznia*\n\n### Zadania\n\n1. Piotr\n2. Anna\n\nZażółć gęślą jaźń."),
  "Główne tematy\n\n- Budżet: 15 000 zł\n- Termin: 15 stycznia\n\nZadania\n\n1. Piotr\n2. Anna\n\nZażółć gęślą jaźń."
);
// Najwyższy użyty poziom to nagłówek 1, reszta to 2.
assert.deepEqual(markdownToNote("### A\n\n#### B").map((n) => n.attrs?.level), [1, 2]);
assert.deepEqual(markdownToNote("# A\n\n### B").map((n) => n.attrs?.level), [1, 2]);

// Nic z treści nie ginie, także to, czego notatka nie formatuje.
assert.equal(text("| Kto | Co |\n|---|---|\n| Anna | **menu** |"), "Kto | Co\n\nAnna | menu");
assert.equal(text("Użyj `npm test`\n\n```\na\n  b\n```"), "Użyj npm test\n\na\n  b");
assert.equal(text("> cytat\n\n---\n\npo"), "cytat\n\npo");
assert.equal(text("[strona](https://x.pl) i https://y.pl"), "strona (https://x.pl) i https://y.pl");
assert.equal(text("- [ ] zrobić\n- [x] **gotowe**"), "- [ ] zrobić\n- [x] gotowe");
assert.equal(text("~~stare~~ a<br>b &amp; c"), "stare a\nb & c");
assert.equal(text("<script>alert(1)</script>"), "<script>alert(1)</script>");
assert.equal(text("linia 1\nlinia 2"), "linia 1\nlinia 2");
assert.equal(text("- a\n  - b\n    1. c\n- d\n\n  akapit"), "- a\n  - b\n    1. c\n- d\n  akapit");

// Formatowanie trafia do bloków eksportu.
const [bold, , both] = noteBlocks(doc("**a** b ***c***"))[0].runs;
assert.deepEqual([bold.bold, bold.italic, both.bold, both.italic], [true, false, true, true]);
const underlined: NoteNode = { type: "doc", content: [{ type: "paragraph", content: [{ type: "text", text: "x", marks: [{ type: "underline" }] }] }] };
assert.equal(noteBlocks(underlined)[0].runs[0].underline, true);
// Każda lista numerowana ma własny numer i początek.
const numbered = noteBlocks(doc("3. a\n4. b\n\nakapit\n\n1. c"));
assert.deepEqual(numbered.map((b) => [b.kind, b.number, b.list]), [["item", 3, 1], ["item", 4, 1], ["paragraph", null, 0], ["item", 1, 2]]);

// Każdy blok pasuje do schematu edytora: punkt listy zaczyna się od akapitu, a tekst nie jest pusty.
const valid = (n: NoteNode): void => {
  if (n.type === "listItem") assert.equal(n.content?.[0].type, "paragraph");
  if (n.type === "text") assert.ok(n.text);
  n.content?.forEach(valid);
};
for (const md of ["- # nagłówek", "-", "1.\n2. x", "- ```\n  kod\n  ```", "**", "", "#", "- > c", "![opis](a.png)"]) valid(doc(md));
assert.equal(text("![opis](a.png)"), "opis");

assert.ok(isEmptyNote(null) && isEmptyNote({ type: "doc", content: [{ type: "paragraph" }] }));
assert.ok(isEmptyNote({ type: "doc", content: [{ type: "paragraph", content: [{ type: "text", text: "  " }, { type: "hardBreak" }] }] }));
assert.ok(!isEmptyNote(doc("a")));

assert.equal(addAiModel(null, null), "");
assert.equal(addAiModel("", "Bielik"), "Bielik");
assert.equal(addAiModel("Bielik", "Bielik"), "Bielik");
assert.equal(addAiModel("Bielik", "Qwen"), "Bielik, Qwen");
for (const lang of ["pl", "en", "de"] as const) {
  const last = aiLabelBlocks(translations[lang], "Bielik").map((b) => b.runs[0].text);
  assert.equal(last.at(-1), AI_MARKER);
  assert.ok(last[1].includes("SiloWhisper, Bielik"));
}
console.log("Notatka OK");
