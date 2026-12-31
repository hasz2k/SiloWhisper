import { useEffect, useRef, useState } from "react";
import { type HistorySort, type HistorySummary, historyClear, historyDelete, historyList } from "../lib/tauri";
import { useLanguage } from "../LanguageContext";
import { languageName } from "../lib/languages";
import { formatClock } from "../lib/time";
import { Notice, Switch } from "./controls";

type Props = {
  /** Ustawienie „zapisuj historię”. */
  enabled: boolean;
  onEnabledChange: (v: boolean) => void;
  /** Rodzic wczytuje wpis i przechodzi do transkrypcji. */
  onOpen: (id: number) => void;
  /** Usunięto wpis (null: wszystkie), razem z notatką. */
  onDeleted: (id: number | null) => void;
};

const SORT_STORAGE_KEY = "ai-transkrypt.history-sort";
const SORTS = { newest: "historySortNewest", used: "historySortUsed", name: "historySortName" } as const;

function savedSort(): HistorySort {
  try {
    const value = localStorage.getItem(SORT_STORAGE_KEY) ?? "";
    return value in SORTS ? (value as HistorySort) : "newest";
  } catch {
    return "newest";
  }
}

export function HistoryPanel({ enabled, onEnabledChange, onOpen, onDeleted }: Props) {
  const { t, lang } = useLanguage();
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState(savedSort);
  const [items, setItems] = useState<HistorySummary[]>([]);
  const [loaded, setLoaded] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [confirmDeleteId, setConfirmDeleteId] = useState<number | null>(null);
  const [confirmClear, setConfirmClear] = useState(false);
  const requestId = useRef(0);

  useEffect(() => {
    const id = ++requestId.current;
    const timer = setTimeout(
      async () => {
        try {
          const list = await historyList(query.trim() || undefined, sort);
          if (requestId.current !== id) return;
          setItems(list);
          setError(null);
        } catch (e: any) {
          if (requestId.current !== id) return;
          setError(e?.message ?? String(e));
        } finally {
          if (requestId.current === id) setLoaded(true);
        }
      },
      loaded ? 250 : 0
    );
    return () => clearTimeout(timer);
    // `loaded` celowo poza zależnościami: zmienia tylko opóźnienie pierwszego wczytania.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [query, sort]);

  async function handleDelete(id: number) {
    if (confirmDeleteId !== id) {
      setConfirmDeleteId(id);
      return;
    }
    setBusy(true);
    try {
      requestId.current++; // wynik trwającego wyszukiwania mógłby przywrócić usunięty wpis
      await historyDelete(id);
      onDeleted(id);
      setItems((prev) => prev.filter((it) => it.id !== id));
      setConfirmDeleteId(null);
    } catch (e: any) {
      setError(e?.message ?? String(e));
    } finally {
      setBusy(false);
    }
  }

  async function handleClear() {
    if (!confirmClear) {
      setConfirmClear(true);
      return;
    }
    setBusy(true);
    try {
      requestId.current++; // odrzuć wynik wyszukiwania, które jeszcze trwa
      await historyClear();
      onDeleted(null);
      setItems([]);
      setConfirmClear(false);
    } catch (e: any) {
      setError(e?.message ?? String(e));
      // Czyszczenie mogło się udać tylko częściowo (np. VACUUM): pokaż to, co naprawdę jest w bazie.
      try {
        setItems(await historyList(query.trim() || undefined, sort));
      } catch {
        // błąd już pokazany wyżej
      }
    } finally {
      setBusy(false);
    }
  }

  const locale = { pl: "pl-PL", en: "en-GB", de: "de-DE" }[lang];

  return (
    <>
      <header className="page__header">
        <div>
          <h1>{t("navHistory")}</h1>
          <p>{t("historySubtitle")}</p>
        </div>
      </header>

      <section className="card toolbar">
        <input
          type="search"
          className="input toolbar__grow"
          aria-label={t("historySearchPlaceholder")}
          placeholder={t("historySearchPlaceholder")}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          autoFocus
        />
        <select
          className="input"
          aria-label={t("historySort")}
          value={sort}
          onChange={(e) => {
            const value = e.target.value as HistorySort;
            setSort(value);
            try {
              localStorage.setItem(SORT_STORAGE_KEY, value);
            } catch {
              // brak localStorage: wybór działa do zamknięcia ekranu
            }
          }}
        >
          {(Object.keys(SORTS) as HistorySort[]).map((s) => <option key={s} value={s}>{t(SORTS[s])}</option>)}
        </select>
        <Switch label={t("historyEnabled")} checked={enabled} onChange={() => onEnabledChange(!enabled)} />
        {confirmClear && (
          <button type="button" className="btn btn--ghost" disabled={busy} onClick={() => setConfirmClear(false)}>
            {t("historyCancel")}
          </button>
        )}
        <button
          type="button"
          className={confirmClear ? "btn btn--danger" : "btn btn--ghost"}
          disabled={busy || (items.length === 0 && !query.trim())}
          onClick={handleClear}
        >
          {confirmClear ? t("historyConfirmClear") : t("historyClearAll")}
        </button>
      </section>

      {error && <Notice kind="error">{error}</Notice>}

      {loaded && items.length === 0 && (
        <div className="card empty">{query.trim() ? t("historyNoResults") : t("historyEmpty")}</div>
      )}

      {items.map((it) => (
        <article key={it.id} className="card history-item">
          <div className="history-item__text">
            <h2>{it.file_name}</h2>
            <div className="hint">
              {[new Date(it.created_at).toLocaleString(locale), formatClock(it.duration_ms), it.language === "auto" ? t("langAuto") : languageName(it.language, lang), it.model_id].join(" · ")}
            </div>
            <p>{it.snippet}</p>
          </div>
          <div className="history-item__actions">
            <button type="button" className="btn" onClick={() => onOpen(it.id)}>{t("historyOpen")}</button>
            <button
              type="button"
              className={confirmDeleteId === it.id ? "btn btn--danger" : "btn btn--ghost"}
              disabled={busy}
              onClick={() => handleDelete(it.id)}
            >
              {confirmDeleteId === it.id ? t("historyConfirmDelete") : t("historyDelete")}
            </button>
            {confirmDeleteId === it.id && (
              <button type="button" className="btn btn--ghost" disabled={busy} onClick={() => setConfirmDeleteId(null)}>
                {t("historyCancel")}
              </button>
            )}
          </div>
        </article>
      ))}
    </>
  );
}
