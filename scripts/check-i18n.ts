// Sprawdza tłumaczenia interfejsu: te same klucze w każdym języku, bez pustych tekstów,
// te same wstawki {n}, {p}… co w polskim. Uruchom: node scripts/check-i18n.ts
import { modelNotes, translations } from "../src/i18n.ts";

const langs = ["pl", "en", "de"] as const;
const errors: string[] = [];
const placeholders = (s: string) => (s.match(/\{[a-z]+\}/gi) ?? []).sort().join(",");

for (const [name, table] of [["translations", translations], ["modelNotes", modelNotes]] as const) {
  const base = (table as Record<string, Record<string, string>>).pl;
  for (const lang of langs) {
    const t = (table as Record<string, Record<string, string> | undefined>)[lang];
    if (!t) {
      errors.push(`${name}: brak języka ${lang}`);
      continue;
    }
    for (const key of Object.keys(base)) {
      const v = t[key];
      if (typeof v !== "string" || !v.trim()) errors.push(`${name}.${lang}.${key}: brak tekstu`);
      else if (placeholders(v) !== placeholders(base[key])) errors.push(`${name}.${lang}.${key}: inne wstawki niż w pl`);
    }
    for (const key of Object.keys(t)) if (!(key in base)) errors.push(`${name}.${lang}.${key}: klucza nie ma w pl`);
  }
}
if (errors.length) {
  console.error(errors.slice(0, 20).join("\n") + (errors.length > 20 ? `\n… razem ${errors.length}` : ""));
  process.exit(1);
}
console.log("i18n OK: pl, en, de");
