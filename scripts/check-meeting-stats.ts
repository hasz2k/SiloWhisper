// Sprawdza metryki spotkania liczone bez AI.
// Uruchom: node scripts/check-meeting-stats.ts
import assert from "node:assert/strict";
import { keywords, meetingStats, overlapMs, pauses, speakerTalk } from "../src/lib/meetingStats.ts";
import type { TranscriptSegment } from "../src/lib/tauri.ts";

const seg = (start_ms: number, end_ms: number, text: string, speaker?: number, track?: "mic" | "system"): TranscriptSegment => ({
  start_ms,
  end_ms,
  text,
  words: [],
  speaker,
  track,
});

// Mówcy: 0 mówi dwa razy z rzędu (jedna wypowiedź), potem 1, potem znowu 0.
const talk = [
  seg(0, 4000, "Dzień dobry wszystkim", 0),
  seg(4500, 6000, "zaczynamy spotkanie", 0),
  seg(9000, 12000, "Dzięki, mam pytanie", 1),
  seg(12000, 14000, "Proszę bardzo", 0),
];
const sp = speakerTalk(talk);
assert.equal(sp.length, 2);
assert.deepEqual(
  sp.map((s) => [s.speaker, s.talkMs, s.turns, s.longestTurnMs, s.words]),
  [
    [0, 7500, 2, 5500, 7],
    [1, 3000, 1, 3000, 3],
  ],
);
assert.ok(Math.abs(sp[0].share - 7500 / 10500) < 1e-9);
assert.ok(Math.abs(sp[0].share + sp[1].share - 1) < 1e-9);
// Bez diaryzacji: pusta lista; segment bez mówcy przerywa wypowiedź.
assert.deepEqual(speakerTalk([seg(0, 1000, "a")]), []);
assert.equal(speakerTalk([seg(0, 1000, "a", 0), seg(1000, 2000, "b"), seg(2000, 3000, "c", 0)])[0].turns, 2);
// Puste słowa nie liczą się.
assert.equal(speakerTalk([seg(0, 1000, "  ", 0)])[0].words, 0);

// Przerwy: 6000→9000 = 3 s (liczona), 4000→4500 = 0,5 s (nie).
assert.deepEqual(pauses(talk), { count: 1, totalMs: 3000, longestMs: 3000 });
assert.deepEqual(pauses([]), { count: 0, totalMs: 0, longestMs: 0 });
// Segmenty nakładające się i nieposortowane: koniec liczony jako najdalszy dotychczasowy.
assert.deepEqual(pauses([seg(5000, 6000, "c"), seg(0, 4000, "a"), seg(1000, 2000, "b")], 500), {
  count: 1,
  totalMs: 1000,
  longestMs: 1000,
});

// Nakładanie: tylko przy dwóch ścieżkach.
assert.equal(overlapMs(talk), null);
assert.equal(overlapMs([seg(0, 1000, "a", 0, "mic")]), null);
const mix = [seg(0, 3000, "a", 0, "mic"), seg(2000, 5000, "b", 1, "system"), seg(2500, 4000, "c", 1, "system"), seg(4500, 6000, "d", 0, "mic")];
// mic: 0–3000, 4500–6000; system (suma): 2000–5000 → przecięcie 1000 + 500.
assert.equal(overlapMs(mix), 1500);

// Słowa kluczowe: wielkość liter bez znaczenia, interpunkcja odcięta, polskie litery zostają.
const kw = keywords([
  seg(0, 1, "Budżet, budżet i jeszcze BUDŻET."),
  seg(1, 2, "Wdrożenie wdrożenie; jest to ważne"),
  seg(2, 3, "Raport raport kot kot"),
]);
assert.deepEqual(kw, [
  { word: "budżet", count: 3 },
  { word: "raport", count: 2 },
  { word: "wdrożenie", count: 2 },
]);
assert.equal(keywords([seg(0, 1, "alfa alfa beta beta gamma gamma")], 2).length, 2);

// Całość.
const all = meetingStats(talk);
assert.equal(all.durationMs, 14000);
assert.equal(all.speechMs, 10500);
assert.equal(all.speakers.length, 2);
assert.equal(all.overlapMs, null);
assert.equal(all.pauses.count, 1);
const empty = meetingStats([]);
assert.deepEqual([empty.durationMs, empty.speechMs, empty.speakers, empty.keywords], [0, 0, [], []]);

// Czasowniki mówienia i resztki skrótów („didn't” → „didn”) nie są słowami kluczowymi.
assert.deepEqual(keywords([seg(0, 1000, "He said budget. She said talking about budget, didn't, didn't talking")]), [{ word: "budget", count: 2 }]);
assert.deepEqual(keywords([seg(0, 1000, "Mówił, mówił, faktura, faktura; sagte, sagte")]), [{ word: "faktura", count: 2 }]);

assert.deepEqual(keywords([seg(0, 1000, "First, first, making, making; sposób, sposób")]), []);

// Dopiski Whispera nie są wypowiedzią (bez mówcy, słów i czasu mowy), ale nie są też ciszą.
const noted = meetingStats([
  seg(0, 1000, "Dzień dobry", 0),
  seg(1000, 6000, "[SPEAKING POLISH]", 1),
  seg(6000, 7000, "[MUZYKA] (śmiech).", 0),
  seg(7000, 8000, "(śmiech) do widzenia", 0),
]);
assert.deepEqual(noted.speakers.map((s) => [s.speaker, s.talkMs, s.turns]), [[0, 2000, 1]]);
assert.deepEqual([noted.durationMs, noted.speechMs, noted.pauses.count, noted.keywords], [8000, 2000, 0, []]);

console.log("Metryki spotkania OK");
