// Sprawdza sekcję statystyk dopisywaną do eksportu PDF i DOCX.
// Uruchom: node scripts/check-stats-text.ts
import assert from "node:assert/strict";
import { translations } from "../src/i18n.ts";
import { meetingStats } from "../src/lib/meetingStats.ts";
import { withStatsText } from "../src/lib/statsText.ts";
import type { TranscriptSegment } from "../src/lib/tauri.ts";

const seg = (start_ms: number, end_ms: number, text: string, speaker?: number, track?: "mic" | "system"): TranscriptSegment => ({
  start_ms, end_ms, text, words: [], speaker, track,
});
const pl = translations.pl;

// Dwie ścieżki i dwóch mówców: wszystkie wiersze. „$&” w nazwie i w słowach zostaje dosłownie.
const both = meetingStats([
  seg(0, 6000, "budżet projektu", 0, "mic"),
  seg(5000, 8000, "budżet gotowy", 1, "system"),
  seg(11000, 12000, "tak", 0, "mic"),
]);
assert.equal(
  withStatsText("Ania: budżet projektu\n\n", both, pl, (id) => ["Ania $&", "Jan"][id]),
  `Ania: budżet projektu

---
Statystyki spotkania

Długość nagrania: 0:12
Czas mowy: 0:09
Przerwy dłuższe niż 2 s: 1, razem 0:03, najdłuższa 0:03
Mówienie jednocześnie: 0:01

Ania $&: Czas mówienia 0:07 (70%), Wypowiedzi 2, Najdłuższa 0:06, Słowa 3
Jan: Czas mówienia 0:03 (30%), Wypowiedzi 1, Najdłuższa 0:03, Słowa 2

Najczęstsze słowa: budżet (2)

Policzone z transkrypcji, bez AI.
`,
);

// Bez mówców, drugiej ścieżki i powtórzonych słów nie ma ich wierszy ani podwójnych pustych linii.
const plain = withStatsText("x", meetingStats([seg(0, 3000, "jeden dwa")]), pl, String);
assert.equal(
  plain,
  "x\n\n---\nStatystyki spotkania\n\nDługość nagrania: 0:03\nCzas mowy: 0:03\nPrzerwy dłuższe niż 2 s: 0\n\nPoliczone z transkrypcji, bez AI.\n",
);

// Bez segmentów tekst zostaje bez zmian.
assert.equal(withStatsText("x\n", meetingStats([]), pl, String), "x\n");

for (const lang of ["pl", "en", "de"] as const) {
  const out = withStatsText("x", both, translations[lang], (id) => `#${id + 1}`);
  assert.ok(out.includes(translations[lang].statsTitle) && !/\{[a-z]+\}/.test(out), lang);
}
console.log("Statystyki w eksporcie OK: pl, en, de");
