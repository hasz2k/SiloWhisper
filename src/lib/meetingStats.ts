import type { TranscriptSegment } from "./tauri";

/**
 * Metryki spotkania liczone wprost z segmentów transkrypcji, bez modelu AI.
 * To pomiar, a nie treść wygenerowana, więc nie wymaga oznaczenia z art. 50 AI Act.
 */

/** Przerwa krótsza niż tyle ms nie jest liczona jako cisza. */
export const PAUSE_MIN_MS = 2000;

export type SpeakerStats = {
  speaker: number;
  /** Suma długości segmentów mówcy (ms). */
  talkMs: number;
  /** Udział w czasie mówienia wszystkich mówców, 0–1. */
  share: number;
  /** Liczba wypowiedzi: kolejne segmenty tego samego mówcy to jedna wypowiedź. */
  turns: number;
  /** Najdłuższa wypowiedź (ms): suma jej segmentów, bez przerw między nimi, więc nigdy nie przekracza `talkMs`. */
  longestTurnMs: number;
  /** Liczba słów (tekst segmentów podzielony na białych znakach). */
  words: number;
};

export type PauseStats = { count: number; totalMs: number; longestMs: number };

export type Keyword = { word: string; count: number };

export type MeetingStats = {
  /** Od 0 do końca ostatniego segmentu (ms). */
  durationMs: number;
  /** Suma czasu, w którym ktokolwiek mówi (nakładające się segmenty liczone raz). */
  speechMs: number;
  speakers: SpeakerStats[];
  pauses: PauseStats;
  /** Czas jednoczesnego mówienia mikrofonu i dźwięku systemu; null, gdy nagranie nie ma dwóch ścieżek. */
  overlapMs: number | null;
  keywords: Keyword[];
};

/** Słowa pomijane w słowach kluczowych (PL, EN, DE); krótsze niż 4 litery i tak są pomijane. */
const STOPWORDS = new Set(
  (
    // PL
    "jest jestem jesteś jesteśmy są było była były będzie będą mamy macie mają może można tylko także także " +
    "tego temu tym tych tymi taki taka takie tak też jeszcze już teraz wtedy tutaj tam gdzie kiedy który która które " +
    "którzy których którym jako jak żeby aby czyli więc albo lub oraz ale bardzo bardziej trochę wszystko wszyscy " +
    "wszystkich coś ktoś nic nikt mnie mną tobą sobie siebie jego jej ich nami wami nasz nasza nasze wasz wasza " +
    "przez przed przy pod nad między dla bez około tylko właśnie znaczy wiesz wiecie prawda dobrze okej proszę " +
    "dziękuję chyba może musimy trzeba będę byłem była było ponieważ dlatego jednak natomiast potem później " +
    "mówi mówię mówić mówił mówiła mówimy mówią powiedział powiedziała powiedzieć powiem rzecz rzeczy sposób " +
    // EN
    "that this these those there their them they then than what when where which while with would could should " +
    "about after again also because been before being both does doing from have having here into just like more " +
    "most much only other over same some such very will your yours okay yeah really think know going want " +
    "were said says saying tell told talk talks talking talked thing things something anything everything gonna " +
    "maybe actually well even still didn doesn wasn weren isn aren couldn wouldn shouldn haven hasn " +
    "first second last make makes making made " +
    // DE
    "aber alle also auch bitte dann dass denn dich diese dieser dieses doch eine einem einen einer eines habe " +
    "haben hier immer jetzt kann können mich mein meine mehr nach nicht noch nur oder schon sehr sein seine sich " +
    "sind über und unter viel wann warum was weil wenn werden wird wir wie wieder wo zum zur ganz gibt also " +
    "sagt sagte sagen gesagt reden redet waren hatte hatten etwas alles " +
    "erste ersten machen macht gemacht"
  ).split(" "),
);

/** Dopiski Whispera zamiast mowy: „[MUZYKA]”, „(śmiech)”, „*śpiew*”, „♪ la la ♪” (jak `only_bracketed` w napisach na żywo). */
const NOTES = /\[[^\]]*\]|\([^)]*\)|\*[^*]*\*|♪[^♪]*♪/gu;

/** Czy segment to same dopiski, bez żadnego wypowiedzianego słowa. */
function onlyNotes(text: string): boolean {
  const rest = text.replace(NOTES, "");
  return rest !== text && !/[\p{L}\p{N}]/u.test(rest);
}

/** Statystyki mówców z segmentów z numerem mówcy, rosnąco po numerze; pusta lista bez diaryzacji. */
export function speakerTalk(segments: TranscriptSegment[]): SpeakerStats[] {
  const stats = new Map<number, Omit<SpeakerStats, "share">>();
  // Bieżąca wypowiedź: kolejne segmenty tego samego mówcy; segment bez mówcy ją kończy.
  let run: { speaker: number; talkMs: number } | null = null;
  const closeRun = () => {
    if (!run) return;
    const st = stats.get(run.speaker)!;
    st.turns += 1;
    st.longestTurnMs = Math.max(st.longestTurnMs, run.talkMs);
    run = null;
  };

  for (const s of segments) {
    if (typeof s.speaker !== "number") {
      closeRun();
      continue;
    }
    let st = stats.get(s.speaker);
    if (!st) {
      st = { speaker: s.speaker, talkMs: 0, turns: 0, longestTurnMs: 0, words: 0 };
      stats.set(s.speaker, st);
    }
    const ms = Math.max(0, s.end_ms - s.start_ms);
    st.talkMs += ms;
    st.words += s.text.trim().split(/\s+/).filter(Boolean).length;
    if (run && run.speaker === s.speaker) {
      run.talkMs += ms;
    } else {
      closeRun();
      run = { speaker: s.speaker, talkMs: ms };
    }
  }
  closeRun();

  const total = [...stats.values()].reduce((sum, st) => sum + st.talkMs, 0);
  return [...stats.values()]
    .map((st) => ({ ...st, share: total === 0 ? 0 : st.talkMs / total }))
    .sort((a, b) => a.speaker - b.speaker);
}

/** Przerwy dłuższe lub równe `minMs` między segmentami (posortowanymi po starcie; segmenty mogą się nakładać). */
export function pauses(segments: TranscriptSegment[], minMs: number = PAUSE_MIN_MS): PauseStats {
  // Sort segments by start_ms
  const sortedSegments = [...segments].sort((a, b) => a.start_ms - b.start_ms);

  if (sortedSegments.length === 0) {
    return { count: 0, totalMs: 0, longestMs: 0 };
  }

  let reach = sortedSegments[0].end_ms;
  let count = 0;
  let totalMs = 0;
  let longestMs = 0;

  for (let i = 1; i < sortedSegments.length; i++) {
    const s = sortedSegments[i];
    const gap = s.start_ms - reach;
    if (gap >= minMs) {
      count += 1;
      totalMs += gap;
      longestMs = Math.max(longestMs, gap);
    }
    reach = Math.max(reach, s.end_ms);
  }

  return { count, totalMs, longestMs };
}

/** Suma przedziałów [start, koniec): posortowane, nakładające się i stykające się złączone. */
function union(intervals: [number, number][]): [number, number][] {
  const sorted = [...intervals].sort((a, b) => a[0] - b[0]);
  const merged: [number, number][] = [];
  for (const [start, end] of sorted) {
    const last = merged[merged.length - 1];
    if (last && start <= last[1]) last[1] = Math.max(last[1], end);
    else merged.push([start, end]);
  }
  return merged;
}

const intervals = (segments: TranscriptSegment[]): [number, number][] =>
  segments.map((s) => [s.start_ms, s.end_ms]);

/** Suma przecięcia czasu segmentów ścieżki "mic" z czasem segmentów ścieżki "system"; null, gdy brakuje którejś ścieżki. */
export function overlapMs(segments: TranscriptSegment[]): number | null {
  const micSegments = segments.filter((s) => s.track === "mic");
  const systemSegments = segments.filter((s) => s.track === "system");

  if (micSegments.length === 0 || systemSegments.length === 0) {
    return null;
  }

  const micUnion = union(intervals(micSegments));
  const systemUnion = union(intervals(systemSegments));

  // Calculate intersection of two sorted interval lists
  let i = 0;
  let j = 0;
  let totalIntersectionMs = 0;

  while (i < micUnion.length && j < systemUnion.length) {
    const [micStart, micEnd] = micUnion[i];
    const [sysStart, sysEnd] = systemUnion[j];

    const start = Math.max(micStart, sysStart);
    const end = Math.min(micEnd, sysEnd);

    if (start < end) {
      totalIntersectionMs += end - start;
    }

    if (micEnd < sysEnd) {
      i++;
    } else {
      j++;
    }
  }

  return totalIntersectionMs;
}

/** Najczęstsze słowa (min. 4 litery, bez STOPWORDS, co najmniej 2 wystąpienia), malejąco po liczbie, przy remisie alfabetycznie. */
export function keywords(segments: TranscriptSegment[], limit: number = 10): Keyword[] {
  const wordCounts = new Map<string, number>();

  for (const segment of segments) {
    const text = segment.text.toLowerCase();
    const words = text.match(/\p{L}+/gu) ?? [];

    for (const word of words) {
      if (word.length >= 4 && !STOPWORDS.has(word)) {
        wordCounts.set(word, (wordCounts.get(word) ?? 0) + 1);
      }
    }
  }

  const sorted = Array.from(wordCounts.entries())
    .filter(([, count]) => count >= 2)
    .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))
    .slice(0, limit);

  return sorted.map(([word, count]) => ({ word, count }));
}

/** Wszystkie metryki naraz. Dopiski Whispera nie są mową, ale nie liczą się też jako cisza. */
export function meetingStats(segments: TranscriptSegment[]): MeetingStats {
  const spoken = segments.filter((s) => !onlyNotes(s.text));
  return {
    durationMs: segments.reduce((max, s) => Math.max(max, s.end_ms), 0),
    speechMs: union(intervals(spoken)).reduce((sum, [start, end]) => sum + (end - start), 0),
    speakers: speakerTalk(spoken),
    pauses: pauses(segments),
    overlapMs: overlapMs(spoken),
    keywords: keywords(spoken),
  };
}
