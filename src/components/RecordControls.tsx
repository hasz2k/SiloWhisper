import { useEffect, useState } from "react";
import type { AudioSource } from "../lib/tauri";
import { useLanguage } from "../LanguageContext";
import { Segmented } from "./controls";
import { Icon } from "./Icon";

export type CaptureMode = "mic" | "system" | "mix";

/** Wybór źródła nagrania: co nagrać i z którego urządzenia. Ten sam na ekranie transkrypcji i napisów na żywo. */
export type CaptureChoice = {
  sources: AudioSource[];
  mixSupported: boolean;
  mode: CaptureMode;
  onMode: (mode: CaptureMode) => void;
  systemId: string;
  onSystemId: (id: string) => void;
  micId: string;
  onMicId: (id: string) => void;
  disabled: boolean;
};

export function CaptureSource(c: CaptureChoice) {
  const { t } = useLanguage();
  const of = (kind: string) => c.sources.filter((s) => s.kind === kind);
  const modes = [
    ...(of("mic").length > 0 ? [{ value: "mic" as const, label: t("sourceMic") }] : []),
    ...(of("system").length > 0 ? [{ value: "system" as const, label: t("sourceSystem") }] : []),
    ...(c.mixSupported ? [{ value: "mix" as const, label: t("sourceMix") }] : []),
  ];
  if (modes.length === 0) return null;

  const device = (kind: "mic" | "system", value: string, onChange: (id: string) => void) => (
    <label className="field">
      <span className="field__label">{t(kind === "mic" ? "sourceMic" : "sourceSystem")}</span>
      <select className="select" value={value} disabled={c.disabled} onChange={(e) => onChange(e.target.value)}>
        {of(kind).map((s) => (
          <option key={s.id} value={s.id}>
            {s.id === "default-system" || s.id === "default-mic" ? t("sourceDefault") : s.name}
          </option>
        ))}
      </select>
    </label>
  );

  return (
    <div className="capture">
      <Segmented label={t("sourceLabel")} value={c.mode} options={modes} onChange={c.onMode} disabled={c.disabled} className="segmented--fill" />
      <div className="capture__devices">
        {c.mode !== "mic" && device("system", c.systemId, c.onSystemId)}
        {c.mode !== "system" && device("mic", c.micId, c.onMicId)}
      </div>
    </div>
  );
}

/** Czas trwania nagrania; `startedAt` puste = 00:00. */
export function RecordTimer({ startedAt }: { startedAt: number | null }) {
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    if (startedAt === null) return;
    setNow(Date.now());
    const timer = setInterval(() => setNow(Date.now()), 500);
    return () => clearInterval(timer);
  }, [startedAt]);
  const total = startedAt === null ? 0 : Math.max(0, Math.floor((now - startedAt) / 1000));
  const pad = (n: number) => String(n).padStart(2, "0");
  const hours = Math.floor(total / 3600);
  return (
    <span className="timer">
      {startedAt !== null && <span className="rec-dot" />}
      {hours > 0 && `${hours}:`}
      {pad(Math.floor((total % 3600) / 60))}:{pad(total % 60)}
    </span>
  );
}

type ButtonProps = {
  recording: boolean;
  starting: boolean;
  disabled: boolean;
  onStart: () => void;
  onStop: () => void;
  startLabel: string;
};

export function RecordButton({ recording, starting, disabled, onStart, onStop, startLabel }: ButtonProps) {
  const { t } = useLanguage();
  return recording ? (
    <button type="button" className="btn btn--rec" onClick={onStop}>
      <Icon name="stop" size={16} />
      {t("recordStop")}
    </button>
  ) : (
    <button type="button" className="btn btn--rec" disabled={disabled || starting} onClick={onStart}>
      <Icon name="dot" size={14} />
      {starting ? t("recordStarting") : startLabel}
    </button>
  );
}
