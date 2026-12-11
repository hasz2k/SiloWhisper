import { useState } from "react";
import { TranscriptSegment } from "../lib/tauri";

type Props = {
  text: string;
  segments?: TranscriptSegment[];
  placeholder?: string;
  timestampsLabel?: string;
  /** Nazwa mówcy po numerze (gdy było rozpoznawanie mówców). */
  speakerName?: (id: number) => string;
};

function formatShortTime(ms: number): string {
  const totalSecs = Math.floor(ms / 1000);
  const hours = Math.floor(totalSecs / 3600);
  const minutes = Math.floor((totalSecs % 3600) / 60);
  const seconds = totalSecs % 60;
  const pad = (n: number) => String(n).padStart(2, "0");
  return hours > 0
  ? `${pad(hours)}:${pad(minutes)}:${pad(seconds)}`
  : `${pad(minutes)}:${pad(seconds)}`;
}

export function TranscriptionView({
  text,
  segments = [],
  placeholder,
  timestampsLabel = "Timestamps",
  speakerName,
}: Props) {
  const [showTimestamps, setShowTimestamps] = useState(false);

  if (!text) {
    return (
      <div className="transcription">
      <div className="transcription__placeholder">
      {placeholder ?? "Transkrypcja pojawi się tutaj…"}
      </div>
      </div>
    );
  }

  const displayedText =
  showTimestamps && segments.length > 0
  ? segments
  .map(
    (s) =>
    `[${formatShortTime(s.start_ms)} → ${formatShortTime(s.end_ms)}] ${
      speakerName && typeof s.speaker === "number" ? `${speakerName(s.speaker)}: ` : ""
    }${s.text}`
  )
  .join("\n")
  : text;

  return (
    <div className="transcription">
    {segments.length > 0 && (
      <div
      style={{
        display: "flex",
        justifyContent: "flex-end",
        marginBottom: 6,
      }}
      >
      <label
      style={{
        display: "inline-flex",
        alignItems: "center",
        gap: 6,
        fontSize: 12,
        color: "var(--text-dim)",
                             cursor: "pointer",
      }}
      >
      <input
      type="checkbox"
      checked={showTimestamps}
      onChange={(e) => setShowTimestamps(e.target.checked)}
      />
      {timestampsLabel}
      </label>
      </div>
    )}
    <textarea
    className="transcription__area"
    value={displayedText}
    readOnly
    spellCheck={false}
    />
    </div>
  );
}
