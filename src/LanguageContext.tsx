import { createContext, useContext, useEffect, useState, ReactNode } from "react";
import { Lang, translations } from "./i18n";

const STORAGE_KEY = "ai-transkrypt.ui-lang";

function detectInitialLang(): Lang {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved === "pl" || saved === "en" || saved === "de") {
      return saved;
    }
  } catch {
    // ignore storage access errors
  }

  const candidates =
  typeof navigator !== "undefined"
  ? navigator.languages && navigator.languages.length > 0
  ? navigator.languages
  : [navigator.language]
  : [];

  const primary = (candidates[0] || "en").toLowerCase();
  return primary.startsWith("pl") ? "pl" : primary.startsWith("de") ? "de" : "en";
}

type ContextType = {
  lang: Lang;
  setLang: (lang: Lang) => void;
  t: (key: keyof typeof translations.pl) => string;
};

const LanguageContext = createContext<ContextType | null>(null);

export function LanguageProvider({ children }: { children: ReactNode }) {
  const [lang, setLangState] = useState<Lang>(detectInitialLang);

  const setLang = (next: Lang) => {
    setLangState(next);
    try {
      localStorage.setItem(STORAGE_KEY, next);
    } catch {
      // ignore storage access errors
    }
  };

  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);

  const t = (key: keyof typeof translations.pl) => translations[lang][key];

  return (
    <LanguageContext.Provider value={{ lang, setLang, t }}>
    {children}
    </LanguageContext.Provider>
  );
}

export function useLanguage() {
  const ctx = useContext(LanguageContext);
  if (!ctx) throw new Error("useLanguage must be used within LanguageProvider");
  return ctx;
}
