import { openUrl } from "@tauri-apps/plugin-opener";
import { useLanguage } from "../LanguageContext";
import type { TranslationKey } from "../i18n";
import { pricingUrl } from "../lib/tauri";

/** Przyciski pod wynikiem skróconym w wersji darmowej: „Kup Pro” (cennik w przeglądarce) i „Mam klucz”. */
export function ProUpsell({ onHaveKey }: { onHaveKey: () => void }) {
  const { t, lang } = useLanguage();
  return (
    <span className="pro-upsell">
      <button className="btn btn--primary" onClick={() => openUrl(pricingUrl(lang))}>
        {t("buyPro")}
      </button>{" "}
      <button className="btn" onClick={onHaveKey}>
        {t("haveKey")}
      </button>
    </span>
  );
}

/** Linia przed uruchomieniem funkcji Pro: ile pełnych użyć zostało albo że będzie podgląd. */
export function proHint(t: (key: TranslationKey) => string, left: number, previewKey: "proPreviewSpeakers" | "proPreviewSummary"): string {
  if (left <= 0) return t(previewKey);
  if (left === 1) return t("proLeftOne");
  return t("proLeft").replace("{n}", String(left));
}
