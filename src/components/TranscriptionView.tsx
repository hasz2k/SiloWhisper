import { type ReactNode, useState } from "react";
import { copyToClipboard, type TranscriptSegment } from "../lib/tauri";
import { formatClock } from "../lib/time";
import { useLanguage } from "../LanguageContext";
import { Segmented } from "./controls";
import { Icon } from "./Icon";

type Props = {
  /** Nazwa pliku, którego tekst widać. */
  name: string;
  text: string;
  segments: TranscriptSegment[];
  /** Nazwa mówcy po numerze (gdy było rozpoznawanie mówców). */
  speakerName?: (id: number) => string;
  onError: (message: string) => void;
  /** Eksport i asystent AI. */
  actions: ReactNode;
  /** Pola z nazwami mówców. */
  children?: ReactNode;
};

/** Kolory mówców; od siódmego mówcy zaczynają się od nowa. */
const SPEAKER_COLORS = ["#7fb0ff", "#fbbf24", "#5eead4", "#f0abfc", "#fda4af", "#a3e635"];
export const speakerColor = (id: number) => SPEAKER_COLORS[id % SPEAKER_COLORS.length];

/** Gotowy tekst: zwykły albo podzielony na fragmenty z czasem. */
export function TranscriptionView({ name, text, segments, speakerName, onError, actions, children }: Props) {
  const { t } = useLanguage();
  const [view, setView] = useState<"text" | "time">("text");
  const [copied, setCopied] = useState(false);
  const timed = view === "time" && segments.length > 0;
  const speakerOf = (s: TranscriptSegment) => (speakerName && typeof s.speaker === "number" ? speakerName(s.speaker) : null);

  async function copy() {
    const value = timed
      ? segments
          .map((s) => {
            const who = speakerOf(s);
            return `[${formatClock(s.start_ms)} → ${formatClock(s.end_ms)}] ${who ? `${who}: ` : ""}${s.text.trim()}`;
          })
          .join("\n")
      : text;
    try {
      await copyToClipboard(value);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch (e: any) {
      onError(e?.message ?? String(e));
    }
  }

  return (
    <section className="card transcript" aria-label={t("transcriptTitle")}>
      <div className="transcript__bar">
        <h2 className="transcript__name" title={name}>{name}</h2>
        {segments.length > 0 && (
          <Segmented
            label={t("transcriptView")}
            value={view}
            onChange={setView}
            options={[
              { value: "text", label: t("transcriptText") },
              { value: "time", label: t("transcriptTimed") },
            ]}
          />
        )}
        <span className="toolbar__space" />
        <button type="button" className="btn btn--ghost" onClick={copy}>
          <Icon name={copied ? "check" : "copy"} size={16} />
          {t(copied ? "aiCopied" : "aiCopy")}
        </button>
        {actions}
      </div>
      {children}
      <div className="transcript__body" tabIndex={0}>
        {timed
          ? segments.map((s, i) => {
              const who = speakerOf(s);
              return (
                <p key={i} className="transcript__segment">
                  <span className="transcript__time">{formatClock(s.start_ms)}</span>
                  <span>
                    {who && <strong style={{ color: speakerColor(s.speaker as number) }}>{who}: </strong>}
                    {s.text.trim()}
                  </span>
                </p>
              );
            })
          : text}
      </div>
    </section>
  );
}
