import { TranscriptSegment } from "./tauri";

/** Numery mówców obecne w segmentach, rosnąco, bez powtórzeń. Pusta lista: brak diaryzacji. */
export function speakerIds(segments: TranscriptSegment[]): number[] {
  const ids = new Set<number>();
  for (const s of segments) {
    if (typeof s.speaker === "number") {
      ids.add(s.speaker);
    }
  }
  return Array.from(ids).sort((a, b) => a - b);
}

/**
 * Tekst z etykietami mówców: kolejne segmenty tego samego mówcy łączy w jeden akapit
 * „Nazwa: tekst1 tekst2”, akapity oddziela pustą linią ("\n\n"). Segment bez mówcy
 * (speaker undefined lub null) tworzy akapit bez etykiety i zawsze zamyka poprzedni akapit.
 * Tekst segmentów przycinany (trim); puste teksty pomijane.
 */
export function buildSpeakerText(segments: TranscriptSegment[], name: (id: number) => string): string {
  const paragraphs: string[] = [];
  let current: { speaker: number | null; parts: string[] } | null = null;

  for (const s of segments) {
    const t = s.text.trim();
    if (!t) continue;

    const sp = typeof s.speaker === "number" ? s.speaker : null;

    if (current && sp !== null && current.speaker === sp) {
      current.parts.push(t);
    } else {
      if (current) {
        paragraphs.push(current.speaker === null ? current.parts.join(" ") : `${name(current.speaker)}: ${current.parts.join(" ")}`);
      }
      current = { speaker: sp, parts: [t] };
    }
  }

  if (current) {
    paragraphs.push(current.speaker === null ? current.parts.join(" ") : `${name(current.speaker)}: ${current.parts.join(" ")}`);
  }

  return paragraphs.join("\n\n");
}
