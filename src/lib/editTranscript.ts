import type { TranscriptSegment, TranscriptWord } from "./tauri";

/** Poprawki transkrypcji. Funkcje nie zmieniają wejścia; gdy nic się nie zmienia, zwracają tę samą tablicę. */

const tokens = (text: string) => text.split(/\s+/).filter(Boolean);
const clean = (text: string) => tokens(text).join(" ");

/** Pary [stare, nowe] słów, które zostały bez zmian (najdłuższy wspólny podciąg). */
function unchangedWords(a: string[], b: string[]): [number, number][] {
  let start = 0;
  while (start < a.length && start < b.length && a[start] === b[start]) start++;
  let end = 0;
  while (end < a.length - start && end < b.length - start && a[a.length - 1 - end] === b[b.length - 1 - end]) end++;
  const n = a.length - start - end;
  const m = b.length - start - end;

  const pairs: [number, number][] = [];
  for (let i = 0; i < start; i++) pairs.push([i, i]);
  const len = Array.from({ length: n + 1 }, () => new Uint32Array(m + 1));
  for (let i = n - 1; i >= 0; i--) {
    for (let j = m - 1; j >= 0; j--) {
      len[i][j] = a[start + i] === b[start + j] ? len[i + 1][j + 1] + 1 : Math.max(len[i + 1][j], len[i][j + 1]);
    }
  }
  for (let i = 0, j = 0; i < n && j < m; ) {
    if (a[start + i] === b[start + j]) pairs.push([start + i++, start + j++]);
    else if (len[i + 1][j] >= len[i][j + 1]) i++;
    else j++;
  }
  for (let i = end; i > 0; i--) pairs.push([a.length - i, b.length - i]);
  return pairs;
}

/** Rozkłada słowa w podanym czasie, proporcjonalnie do ich długości. */
function spread(words: string[], from: number, to: number): TranscriptWord[] {
  const total = words.reduce((n, w) => n + w.length, 0);
  let done = 0;
  return words.map((text) => {
    const at = (n: number) => Math.round(from + ((to - from) * n) / total);
    const start_ms = at(done);
    done += text.length;
    return { start_ms, end_ms: at(done), text, p: 1 };
  });
}

/** Krótszej przerwy między słowami nie dzielimy na dopisane słowa: biorą wtedy część czasu sąsiada. */
const MIN_WORD_MS = 80;

/** Słowa nowego tekstu: niezmienione z dawnymi czasami, zmienione w czasie tych, które zastąpiły. */
function retime(seg: TranscriptSegment, text: string): TranscriptWord[] {
  const old = seg.words;
  const next = tokens(text);
  if (old.length === 0) {
    // Fragment wyczyszczony i wpisany od nowa: bez słów długi napis nie dałby się podzielić.
    return seg.text.trim() ? [] : spread(next, seg.start_ms, seg.end_ms);
  }
  const out: TranscriptWord[] = [];
  let i = 0;
  let j = 0;
  for (const [pi, pj] of [...unchangedWords(old.map((w) => w.text.trim()), next), [old.length, next.length]]) {
    if (pj > j) {
      let added = next.slice(j, pj);
      let from = i < pi ? old[i].start_ms : (out[out.length - 1]?.end_ms ?? seg.start_ms);
      const to = i < pi ? old[pi - 1].end_ms : (old[pi]?.start_ms ?? seg.end_ms);
      const prev = out[out.length - 1];
      if (to - from < MIN_WORD_MS * added.length && prev) {
        out.pop();
        added = [prev.text, ...added];
        from = prev.start_ms;
      }
      out.push(...spread(added, from, Math.max(from, to)));
    }
    if (pi < old.length) out.push(old[pi]);
    i = pi + 1;
    j = pj + 1;
  }
  return out;
}

function replace(segs: TranscriptSegment[], i: number, count: number, ...next: TranscriptSegment[]): TranscriptSegment[] {
  return [...segs.slice(0, i), ...next, ...segs.slice(i + count)];
}

export function setSegmentText(segs: TranscriptSegment[], i: number, text: string): TranscriptSegment[] {
  const value = clean(text);
  if (value === clean(segs[i].text)) return segs;
  return replace(segs, i, 1, { ...segs[i], text: value, words: retime(segs[i], value) });
}

/** Dzieli fragment w miejscu kursora. `text` to tekst z pola edycji, `offset` to pozycja w nim. */
export function splitSegment(segs: TranscriptSegment[], i: number, text: string, offset: number): TranscriptSegment[] {
  const before = clean(text.slice(0, offset));
  const after = clean(text.slice(offset));
  if (!before || !after) return segs;
  const seg = segs[i];
  const words = retime(seg, `${before} ${after}`);
  const cut = tokens(before).length;
  const share = before.length / (before.length + after.length);
  const middle = Math.round(seg.start_ms + (seg.end_ms - seg.start_ms) * share);
  const first = { ...seg, text: before, words: words.slice(0, cut), end_ms: words[cut - 1]?.end_ms ?? middle };
  const second = { ...seg, text: after, words: words.slice(cut), start_ms: words[cut]?.start_ms ?? middle };
  return replace(segs, i, 1, first, second);
}

/** Łączy fragment z następnym; zostaje mówca pierwszego. */
export function mergeWithNext(segs: TranscriptSegment[], i: number): TranscriptSegment[] {
  const a = segs[i];
  const b = segs[i + 1];
  if (!b) return segs;
  let words: TranscriptWord[] = [];
  if (a.words.length > 0 || b.words.length > 0) {
    // Napisy powstają ze słów, więc fragment bez słów dostaje je, inaczej jego tekst by z nich zniknął.
    const wordsOf = (s: TranscriptSegment) => (s.words.length > 0 ? s.words : spread(tokens(s.text), s.start_ms, s.end_ms));
    let last = 0;
    // Ścieżki mikrofonu i systemu nachodzą na siebie: czasy słów nie mogą się cofać.
    words = [...wordsOf(a), ...wordsOf(b)].map((w) => {
      const start_ms = Math.max(w.start_ms, last);
      last = Math.max(w.end_ms, start_ms);
      return start_ms === w.start_ms && last === w.end_ms ? w : { ...w, start_ms, end_ms: last };
    });
  }
  return replace(segs, i, 2, {
    ...a,
    start_ms: Math.min(a.start_ms, b.start_ms),
    end_ms: Math.max(a.end_ms, b.end_ms),
    text: clean(`${a.text} ${b.text}`),
    words,
  });
}

/**
 * Zmienia mówcę. Ścieżka idzie za mówcą, bo po niej program rozpoznaje „Ja” i „System”.
 * `original` to fragmenty sprzed poprawek: mówca mógł stracić w `segs` swój ostatni fragment.
 */
export function setSegmentSpeaker(
  segs: TranscriptSegment[],
  i: number,
  speaker: number,
  original: TranscriptSegment[] = []
): TranscriptSegment[] {
  if (segs[i].speaker === speaker) return segs;
  const track = [...original, ...segs].find((s) => s.speaker === speaker)?.track ?? null;
  return replace(segs, i, 1, { ...segs[i], speaker, track });
}

/** Czy fragmenty mają ten sam tekst, mówców i czasy. Czasów słów nie porównuje: po poprawkach są szacowane. */
export function sameContent(a: TranscriptSegment[], b: TranscriptSegment[]): boolean {
  return (
    a.length === b.length &&
    a.every((s, i) => {
      const o = b[i];
      return s.start_ms === o.start_ms && s.end_ms === o.end_ms && (s.speaker ?? null) === (o.speaker ?? null) && clean(s.text) === clean(o.text);
    })
  );
}

/** Cały tekst, złożony tak samo jak po transkrypcji. */
export function plainText(segs: TranscriptSegment[]): string {
  return segs.map((s) => s.text.trim()).filter(Boolean).join(" ");
}
