import { useMemo } from "react";
import { meetingStats } from "../lib/meetingStats";
import type { TranscriptSegment } from "../lib/tauri";
import { formatClock } from "../lib/time";
import { useLanguage } from "../LanguageContext";
import { speakerColor } from "./TranscriptionView";

type Props = {
  segments: TranscriptSegment[];
  /** Nazwa mówcy po numerze (gdy było rozpoznawanie mówców). */
  speakerName?: (id: number) => string;
};

/** Zwijany panel z metrykami spotkania (czas mówienia, przerwy, słowa), liczonymi bez AI. */
export function MeetingStatsPanel({ segments, speakerName }: Props) {
  const { t } = useLanguage();
  const stats = useMemo(() => meetingStats(segments), [segments]);
  if (stats.durationMs <= 0) return null;

  return (
    <details className="stats">
      <summary>{t("statsTitle")}</summary>
      <dl className="stats__grid">
        <dt>{t("statsDuration")}</dt>
        <dd>{formatClock(stats.durationMs)}</dd>
        <dt>{t("statsSpeech")}</dt>
        <dd>{formatClock(stats.speechMs)}</dd>
        <dt>{t("statsPauses")}</dt>
        <dd>
          {t("statsPausesValue")
            .replace("{n}", String(stats.pauses.count))
            .replace("{total}", formatClock(stats.pauses.totalMs))
            .replace("{longest}", formatClock(stats.pauses.longestMs))}
        </dd>
        {stats.overlapMs !== null && (
          <>
            <dt>{t("statsOverlap")}</dt>
            <dd>{formatClock(stats.overlapMs)}</dd>
          </>
        )}
      </dl>
      {stats.speakers.length > 0 && (
        <table className="stats__table">
          <thead>
            <tr>
              <th>{t("statsSpeaker")}</th>
              <th>{t("statsTalk")}</th>
              <th>{t("statsShare")}</th>
              <th>{t("statsTurns")}</th>
              <th>{t("statsLongest")}</th>
              <th>{t("statsWords")}</th>
            </tr>
          </thead>
          <tbody>
            {stats.speakers.map((s) => (
              <tr key={s.speaker}>
                <td>
                  <span className="speakers__dot" style={{ background: speakerColor(s.speaker) }} />
                  {speakerName ? speakerName(s.speaker) : `#${s.speaker + 1}`}
                </td>
                <td>{formatClock(s.talkMs)}</td>
                <td>{Math.round(s.share * 100)}%</td>
                <td>{s.turns}</td>
                <td>{formatClock(s.longestTurnMs)}</td>
                <td>{s.words}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {stats.keywords.length > 0 && (
        <p className="stats__keywords">
          {t("statsKeywords")}: {stats.keywords.map((k) => `${k.word} (${k.count})`).join(", ")}
        </p>
      )}
      <p className="hint">{t("statsNote")}</p>
    </details>
  );
}
