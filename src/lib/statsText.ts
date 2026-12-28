import type { TranslationKey } from "../i18n";
import type { MeetingStats } from "./meetingStats";
import { formatClock } from "./time.ts";

/** Dopisuje statystyki spotkania na końcu tekstu eksportu PDF i DOCX. */
export function withStatsText(text: string, stats: MeetingStats, t: Record<TranslationKey, string>, speakerName: (id: number) => string): string {
  if (stats.durationMs <= 0) return text;

  const blocks: string[] = [];

  // Block A
  blocks.push(text.trimEnd() + "\n\n---\n" + t.statsTitle);

  // Block B
  const blockBLines: string[] = [
    `${t.statsDuration}: ${formatClock(stats.durationMs)}`,
    `${t.statsSpeech}: ${formatClock(stats.speechMs)}`,
    `${t.statsPauses}: ` + (stats.pauses.count === 0 ? "0" : t.statsPausesValue.replace("{n}", String(stats.pauses.count)).replace("{total}", formatClock(stats.pauses.totalMs)).replace("{longest}", formatClock(stats.pauses.longestMs)))
  ];
  if (stats.overlapMs !== null) {
    blockBLines.push(`${t.statsOverlap}: ${formatClock(stats.overlapMs)}`);
  }
  blocks.push(blockBLines.join("\n"));

  // Block C
  if (stats.speakers.length > 0) {
    const blockCLines = stats.speakers.map(s => `${speakerName(s.speaker)}: ${t.statsTalk} ${formatClock(s.talkMs)} (${Math.round(s.share * 100)}%), ${t.statsTurns} ${s.turns}, ${t.statsLongest} ${formatClock(s.longestTurnMs)}, ${t.statsWords} ${s.words}`);
    blocks.push(blockCLines.join("\n"));
  }

  // Block D
  if (stats.keywords.length > 0) {
    const keywordsStr = stats.keywords.map(k => `${k.word} (${k.count})`).join(", ");
    blocks.push(`${t.statsKeywords}: ${keywordsStr}`);
  }

  // Last block
  blocks.push(t.statsNote);

  return blocks.join("\n\n") + "\n";
}
