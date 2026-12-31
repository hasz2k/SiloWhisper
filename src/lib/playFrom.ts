import type { TranscriptSegment } from "./tauri";

/** Czas słowa klikniętego w `text` fragmentu (`offset`: pozycja znaku). */
export function timeAt(segment: Pick<TranscriptSegment, "start_ms" | "end_ms" | "words">, text: string, offset: number): number {
  const before = text.slice(0, offset).match(/\s+/g)?.length ?? 0;
  const total = text.split(/\s+/).length;
  const { words, start_ms, end_ms } = segment;
  if (words.length === 0) return Math.round(start_ms + ((end_ms - start_ms) * before) / total);
  // Silnik mowy bywa, że dzieli tekst inaczej niż spacje: wtedy miejsce jest przybliżone.
  return words[Math.min(words.length - 1, Math.floor((before * words.length) / total))].start_ms;
}

/** Fragment grany w chwili `ms`; w przerwie poprzedni, przed pierwszym -1. */
export function segmentAt(segments: Pick<TranscriptSegment, "start_ms">[], ms: number): number {
  let found = -1;
  segments.forEach((s, i) => {
    if (s.start_ms <= ms) found = i;
  });
  return found;
}
