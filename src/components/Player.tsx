import { type RefObject, useEffect, useRef, useState } from "react";
import { playbackPlay, playbackStop } from "../lib/tauri";
import { formatClock } from "../lib/time";
import { useLanguage } from "../LanguageContext";
import { Icon } from "./Icon";

type Props = {
  /** Plik nagrania. Inny plik wymaga nowego `key`. */
  path: string;
  /** Długość do czasu wczytania pliku: koniec ostatniego fragmentu. */
  estimateMs: number;
  /** Trwa nagrywanie lub transkrypcja: odsłuch wpadłby do nagrania. */
  locked: boolean;
  /** Wpisuje tu funkcję „graj od”. */
  playRef: RefObject<((ms: number) => void) | null>;
  /** Położenie w trakcie grania; null, gdy stoi. */
  onTime: (ms: number | null) => void;
  onError: (message: string) => void;
};

/** Odsłuch nagrania: start, stop i przewijanie. */
export function Player({ path, estimateMs, locked, playRef, onTime, onError }: Props) {
  const { t } = useLanguage();
  const [state, setState] = useState<"stopped" | "loading" | "playing">("stopped");
  const [position, setPosition] = useState(0);
  const [duration, setDuration] = useState(estimateMs);
  /** Rośnie przy każdym poleceniu: spóźniona odpowiedź nie zmienia stanu. */
  const run = useRef(0);
  const time = useRef(onTime);
  time.current = onTime;

  async function play(ms: number) {
    if (locked) return;
    const id = ++run.current;
    setState("loading");
    setPosition(ms);
    time.current(null);
    try {
      const length = await playbackPlay(path, Math.round(ms));
      if (run.current !== id || length === null) return;
      setDuration(length);
      setState("playing");
    } catch (e: any) {
      if (run.current !== id) return;
      setState("stopped");
      onError(`${t("playerError")}: ${e?.message ?? String(e)}`);
    }
  }

  function stop() {
    run.current++;
    setState("stopped");
    time.current(null);
    void playbackStop(false);
  }

  useEffect(() => {
    playRef.current = (ms) => void play(ms);
    return () => {
      playRef.current = null;
    };
  });

  useEffect(() => {
    if (state !== "playing") return;
    const from = position;
    const started = performance.now();
    const timer = setInterval(() => {
      const now = from + performance.now() - started;
      if (now >= duration) {
        setPosition(0);
        stop();
        return;
      }
      setPosition(now);
      time.current(now);
    }, 200);
    return () => clearInterval(timer);
    // Położenie startowe czytamy raz: każde „graj od” przechodzi przez stan „loading”.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [state, duration]);

  useEffect(() => {
    if (locked && state !== "stopped") stop();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [locked]);

  useEffect(
    () => () => {
      run.current++;
      time.current(null);
      void playbackStop(true);
    },
    []
  );

  const max = Math.max(duration, position);
  return (
    <div className="player">
      <button
        type="button"
        className="btn btn--ghost"
        disabled={locked}
        aria-label={t(state === "stopped" ? "playerPlay" : "playerStop")}
        onClick={() => (state === "stopped" ? void play(position) : stop())}
      >
        <Icon name={state === "stopped" ? "play" : "stop"} size={16} />
      </button>
      <input
        type="range"
        className="player__range"
        aria-label={t("playerPosition")}
        aria-valuetext={formatClock(position)}
        min={0}
        max={max}
        step={1000}
        value={position}
        disabled={locked}
        onChange={(e) => {
          const ms = Number(e.target.value);
          // Przeciąganie zatrzymuje; gra dalej po ponownym „Odtwórz”.
          if (state !== "stopped") stop();
          setPosition(ms);
        }}
      />
      <span className="transcript__time player__time">{formatClock(position)} / {formatClock(max)}</span>
      <span className="hint">{t(state === "loading" ? "playerLoading" : "playerHint")}</span>
    </div>
  );
}
