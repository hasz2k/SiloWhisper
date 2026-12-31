// Odsłuch: kliknięte słowo → czas. Uruchom: npm run test:play
import assert from "node:assert/strict";
import { segmentAt, timeAt } from "../src/lib/playFrom.ts";

const words = [
  { start_ms: 1000, end_ms: 1400, text: "Dzień" },
  { start_ms: 1500, end_ms: 1900, text: "dobry" },
  { start_ms: 2500, end_ms: 3000, text: "Państwu" },
];
const seg = { start_ms: 1000, end_ms: 4000, words };
const text = "Dzień dobry Państwu";
assert.equal(timeAt(seg, text, 0), 1000);
assert.equal(timeAt(seg, text, 5), 1000, "koniec pierwszego słowa");
assert.equal(timeAt(seg, text, 6), 1500);
assert.equal(timeAt(seg, text, text.length), 2500);
assert.equal(timeAt({ ...seg, words: [] }, text, 12), 3000, "bez czasów słów: proporcjonalnie");
assert.equal(timeAt({ ...seg, words: words.slice(0, 2) }, text, text.length), 1500, "mniej słów niż w tekście");
assert.equal(timeAt(seg, "", 0), 1000, "pusty fragment");

const segs = [{ start_ms: 500 }, { start_ms: 2000 }, { start_ms: 3000 }];
assert.deepEqual([0, 500, 2500, 9999].map((ms) => segmentAt(segs, ms)), [-1, 0, 1, 2]);
console.log("OK: odsłuch od słowa");
