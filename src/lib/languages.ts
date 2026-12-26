import type { Lang } from "../i18n";

/** Trzy główne języki, zawsze na górze listy. */
export const MAIN_LANGUAGES = ["pl", "en", "de"] as const;
/** Pozostałe języki nagrania: Whisper je zna, a czcionka PDF ma ich litery. */
export const OTHER_LANGUAGES = ["es", "fr", "it", "pt", "nl", "cs", "sk", "uk", "ro", "hu", "sv", "da", "no", "tr"] as const;

/** Języki z listy, których nie zna Parakeet: takie nagranie przepisuje Whisper. */
export const PARAKEET_UNSUPPORTED = ["no", "tr"];

/** Nazwa języka w języku interfejsu, np. „hiszpański”; nieznany kod zostaje kodem. */
export function languageName(code: string, lang: Lang): string {
  try {
    return new Intl.DisplayNames([lang], { type: "language" }).of(code) ?? code;
  } catch {
    return code;
  }
}

/** Pozostałe języki z nazwami, alfabetycznie w języku interfejsu. */
export function otherLanguageOptions(lang: Lang): { code: string; name: string }[] {
  return OTHER_LANGUAGES.map((code) => ({ code, name: capitalize(languageName(code, lang), lang) }))
    .sort((a, b) => a.name.localeCompare(b.name, lang));
}

function capitalize(s: string, lang: Lang): string {
  return s.charAt(0).toLocaleUpperCase(lang) + s.slice(1);
}
