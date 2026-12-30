// Sprawdza poprawianie transkrypcji: czasy słów, podział, łączenie, mówców.
// Uruchom: node scripts/check-edit-transcript.ts
import assert from "node:assert/strict";
import { mergeWithNext, plainText, sameContent, setSegmentSpeaker, setSegmentText, splitSegment } from "../src/lib/editTranscript.ts";
import { trackSpeakers } from "../src/lib/speakers.ts";
import type { TranscriptSegment } from "../src/lib/tauri.ts";

/** Każde słowo trwa 400 ms, potem 100 ms przerwy. */
const seg = (text: string, start = 0, rest: Partial<TranscriptSegment> = {}): TranscriptSegment => {
  const words = text.split(" ").map((w, i) => ({ text: w, start_ms: start + i * 500, end_ms: start + i * 500 + 400, p: 0.9 }));
  return { start_ms: start, end_ms: words[words.length - 1].end_ms, text, words, ...rest };
};
const times = (s: TranscriptSegment) => s.words.map((w) => [w.text, w.start_ms, w.end_ms]);
/** Słowa zgadzają się z tekstem, idą po kolei i mieszczą się w fragmencie. */
const valid = (s: TranscriptSegment) => {
  assert.equal(s.words.map((w) => w.text).join(" "), s.text);
  let last = s.start_ms;
  for (const w of s.words) {
    assert.ok(w.start_ms >= last && w.end_ms >= w.start_ms && w.end_ms <= s.end_ms, JSON.stringify([s.start_ms, s.end_ms, times(s)]));
    last = w.end_ms;
  }
};

// Dwie poprawki naraz: słowa pomiędzy nie zmieniają czasów.
const long = [seg("Pan Kowalsky mówi że żułw jest szybki")];
const fixed = setSegmentText(long, 0, "Pan Kowalski mówi że żółw jest szybki");
valid(fixed[0]);
assert.deepEqual(times(fixed[0])[1], ["Kowalski", 500, 900]);
assert.deepEqual(times(fixed[0])[3], ["że", 1500, 1900]);
assert.deepEqual(times(fixed[0])[4], ["żółw", 2000, 2400]);
assert.equal(long[0].text, "Pan Kowalsky mówi że żułw jest szybki", "wejście bez zmian");

// Ten sam tekst (także z innymi odstępami) to nie poprawka.
assert.equal(setSegmentText(long, 0, "  Pan Kowalsky  mówi że żułw\njest szybki "), long);

// Dopisywanie na początku, w środku i na końcu; usuwanie; zamiana wszystkiego.
for (const text of ["No więc Pan Kowalsky mówi że żułw jest szybki", "Pan Kowalsky mówi że ten żułw jest szybki", "Pan Kowalsky mówi że żułw jest szybki i to bardzo", "Pan mówi szybki", "Zupełnie inne zdanie", "x"]) {
  const s = setSegmentText(long, 0, text)[0];
  valid(s);
  assert.equal(s.text, text);
}
// Pusty tekst, a potem nowy: bez słów, w czasie fragmentu.
const empty = setSegmentText(long, 0, "  ");
assert.deepEqual([empty[0].text, empty[0].words, empty[0].end_ms], ["", [], long[0].end_ms]);
valid(setSegmentText(empty, 0, "Nowy tekst")[0]);
assert.deepEqual(setSegmentText([seg("a b", 0, { words: [] })], 0, "a c")[0].words, [], "silnik bez słów: nie zmyślamy czasów");
// Ręczny powrót do dawnego tekstu.
assert.ok(sameContent(setSegmentText(fixed, 0, long[0].text), long));
assert.ok(!sameContent(fixed, long));

// Podział między słowami, w środku słowa i na krawędzi.
const two = splitSegment(long, 0, long[0].text, "Pan Kowalsky ".length);
assert.deepEqual(two.map((s) => [s.text, s.start_ms, s.end_ms]), [["Pan Kowalsky", 0, 900], ["mówi że żułw jest szybki", 1000, 3400]]);
two.forEach(valid);
splitSegment(long, 0, long[0].text, 6).forEach(valid);
assert.equal(splitSegment(long, 0, long[0].text, 0), long);
assert.equal(splitSegment(long, 0, long[0].text, long[0].text.length), long);
// Podział tekstu poprawionego przed chwilą w polu edycji.
assert.deepEqual(splitSegment(long, 0, "Pan Nowak mówi", 9).map((s) => s.text), ["Pan Nowak", "mówi"]);
// Bez słów czas dzieli się według długości tekstu.
const bare = [seg("aaaa bbbb", 1000, { words: [], end_ms: 2000 })];
assert.deepEqual(splitSegment(bare, 0, "aaaa bbbb", 4).map((s) => [s.start_ms, s.end_ms]), [[1000, 1500], [1500, 2000]]);

// Łączenie: podział i połączenie wracają do tego samego.
assert.deepEqual(mergeWithNext(two, 0), long);
assert.equal(mergeWithNext(long, 0), long);
// Fragment ze słowami i fragment bez słów: napisy nie gubią tekstu.
const mixed = mergeWithNext([seg("ze słowami"), ...bare], 0)[0];
assert.equal(mixed.text, "ze słowami aaaa bbbb");
valid(mixed);
// Nachodzące na siebie ścieżki.
valid(mergeWithNext([seg("jeden dwa trzy"), seg("cztery pięć", 700)], 0)[0]);

// Zmiana mówcy w nagraniu mikrofon + system: „Ja” i „System” zostają.
const tracks = [
  seg("a", 0, { speaker: 0, track: "mic" }),
  seg("b", 1000, { speaker: 1, track: "system" }),
  seg("c", 2000, { speaker: 1, track: "system" }),
];
assert.deepEqual(trackSpeakers(setSegmentSpeaker(tracks, 1, 0)), { me: 0, system: 1 });
assert.equal(setSegmentSpeaker(tracks, 1, 1), tracks);
// Jedyny fragment „Ja” oddany i zabrany z powrotem.
const given = setSegmentSpeaker(tracks, 0, 1);
assert.deepEqual(trackSpeakers(setSegmentSpeaker(given, 0, 0, tracks)), { me: 0, system: 1 });

assert.equal(plainText([seg("Raz."), ...empty, seg("Dwa.")]), "Raz. Dwa.");
console.log("edycja transkrypcji OK");
