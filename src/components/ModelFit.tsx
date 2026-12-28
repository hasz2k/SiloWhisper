import { Fit, SystemInfo, WhisperModelInfo } from "../lib/tauri";
import { useLanguage } from "../LanguageContext";
import { formatDecimal, type Lang } from "../i18n";

const FIT_CLASS: Record<Fit, string> = { ok: "done", tight: "warn", insufficient: "error", unknown: "waiting" };

/** Znaczek „Pasuje / Na granicy / Za mało pamięci”. */
export function FitBadge({ fit }: { fit: Fit }) {
  const { t } = useLanguage();
  const label = {
    ok: t("fitOk"),
    tight: t("fitTight"),
    insufficient: t("fitInsufficient"),
    unknown: t("fitUnknown"),
  }[fit];
  return <span className={`badge badge--${FIT_CLASS[fit]}`}>{label}</span>;
}

export function formatGb(gb: number, lang: Lang): string {
  return gb >= 10 ? `${Math.round(gb)} GB` : `${formatDecimal(gb, lang)} GB`;
}

/** „Twój komputer: 16 GB RAM · karta graficzna 8 GB”. */
export function SystemInfoLine({ info }: { info: SystemInfo | null }) {
  const { t } = useLanguage();
  if (!info) return null;
  let desc: string;
  if (info.ram_gb <= 0) {
    desc = t("setupRamUnknown");
  } else {
    desc = `${Math.round(info.ram_gb)} GB ${t("setupRam")}`;
    if (info.unified_memory) desc += ` (${t("setupUnified")})`;
    if (info.gpu_vram_gb) desc += ` · ${t("setupVram")} ${Math.round(info.gpu_vram_gb)} GB`;
  }
  return (
    <div className="hint">
      {t("setupYourComputer")}: <strong>{desc}</strong>
    </div>
  );
}

/** Kolejność jakości (od najlepszego) — polecamy pierwszy, który pasuje. */
const WHISPER_RANKING = ["large-v3-turbo", "small", "base", "tiny"];
const LLM_RANKING: Record<Lang, string[]> = {
  pl: ["bielik-11b", "bielik-4.5b", "qwen2.5-7b", "qwen2.5-3b"],
  en: ["qwen2.5-7b", "bielik-11b", "qwen2.5-3b", "bielik-4.5b"],
  // Asystent pisze przy niemieckim po angielsku: ta sama kolejność co dla angielskiego.
  de: ["qwen2.5-7b", "bielik-11b", "qwen2.5-3b", "bielik-4.5b"],
};

function bestFitting(models: WhisperModelInfo[], ranking: string[]): string | null {
  for (const fit of ["ok", "unknown"] as Fit[]) {
    const id = ranking.find((r) => models.some((m) => m.id === r && m.fit === fit));
    if (id) return id;
  }
  return null;
}

export function recommendWhisper(models: WhisperModelInfo[]): string | null {
  return bestFitting(models, WHISPER_RANKING) ?? (models.length ? "small" : null);
}

/** Model zaznaczony na start: najlepszy z już pobranych dla tego języka, a nie pierwszy z listy. */
export function bestInstalledLlm(models: WhisperModelInfo[], lang: Lang): string | null {
  const installed = models.filter((m) => m.installed);
  return recommendLlm(installed, lang) ?? installed[0]?.id ?? null;
}

export function recommendLlm(models: WhisperModelInfo[], lang: Lang): string | null {
  return bestFitting(models, LLM_RANKING[lang]);
}
