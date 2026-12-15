import { useEffect, useRef, useState } from "react";
import { HistorySummary, historyClear, historyDelete, historyList } from "../lib/tauri";
import { useLanguage } from "../LanguageContext";

type Props = {
  /** Ustawienie „zapisuj historię”. */
  enabled: boolean;
  onEnabledChange: (v: boolean) => void;
  /** Rodzic wczytuje wpis i zamyka panel. */
  onOpen: (id: number) => void;
  onClose: () => void;
};

function formatDuration(ms: number): string {
  const total = Math.round(ms / 1000);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = String(total % 60).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${s}` : `${m}:${s}`;
}

export function HistoryPanel({ enabled, onEnabledChange, onOpen, onClose }: Props) {
  const { t, lang } = useLanguage();
  const [query, setQuery] = useState("");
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
          const list = await historyList(query.trim() || undefined);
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
  }, [query]);

  async function handleDelete(id: number) {
    if (confirmDeleteId !== id) {
      setConfirmDeleteId(id);
      return;
    }
    setBusy(true);
    try {
      requestId.current++; // wynik trwającego wyszukiwania mógłby przywrócić usunięty wpis
      await historyDelete(id);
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
      setItems([]);
      setConfirmClear(false);
    } catch (e: any) {
      setError(e?.message ?? String(e));
      // Czyszczenie mogło się udać tylko częściowo (np. VACUUM): pokaż to, co naprawdę jest w bazie.
      try {
        setItems(await historyList(query.trim() || undefined));
      } catch {
        // błąd już pokazany wyżej
      }
    } finally {
      setBusy(false);
    }
  }

  const locale = { pl: "pl-PL", en: "en-GB", de: "de-DE" }[lang];

  return (
    <div
      style={{
        position: "fixed",
        inset: 0,
        background: "rgba(0, 0, 0, 0.6)",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        zIndex: 1000,
        padding: 16,
      }}
    >
      <div
        style={{
          background: "var(--bg-card, #18181b)",
          border: "1px solid var(--border, #27272a)",
          borderRadius: 12,
          padding: 24,
          width: "100%",
          maxWidth: 720,
          maxHeight: "90vh",
          overflowY: "auto",
          display: "flex",
          flexDirection: "column",
          gap: 14,
        }}
      >
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
          <h2 style={{ margin: 0, fontSize: 18 }}>{t("historyTitle")}</h2>
          <button className="btn" onClick={onClose}>
            {t("historyClose")}
          </button>
        </div>

        <input
          type="search"
          className="vocabulary__input"
          placeholder={t("historySearchPlaceholder")}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          autoFocus
        />

        {error && <div className="error">⚠ {error}</div>}

        {loaded && items.length === 0 && (
          <div style={{ color: "var(--text-dim)" }}>
            {query.trim() ? t("historyNoResults") : t("historyEmpty")}
          </div>
        )}

        {items.map((it) => (
          <div
            key={it.id}
            style={{
              border: "1px solid var(--border)",
              borderRadius: 8,
              padding: 10,
              display: "flex",
              gap: 12,
              alignItems: "flex-start",
            }}
          >
            <div style={{ flex: 1, minWidth: 0 }}>
              <div style={{ fontWeight: 600, overflowWrap: "anywhere" }}>{it.file_name}</div>
              <div style={{ fontSize: 12, color: "var(--text-dim)", margin: "2px 0 6px" }}>
                {[
                  new Date(it.created_at).toLocaleString(locale),
                  formatDuration(it.duration_ms),
                  it.language,
                  it.model_id,
                ].join(" · ")}
              </div>
              <div style={{ fontSize: 13 }}>{it.snippet}</div>
            </div>
            <div style={{ display: "flex", flexDirection: "column", gap: 6, flexShrink: 0 }}>
              <button className="btn btn--primary" onClick={() => onOpen(it.id)}>
                {t("historyOpen")}
              </button>
              <button
                className={confirmDeleteId === it.id ? "btn btn--danger" : "btn"}
                disabled={busy}
                onClick={() => handleDelete(it.id)}
              >
                {confirmDeleteId === it.id ? t("historyConfirmDelete") : t("historyDelete")}
              </button>
              {confirmDeleteId === it.id && (
                <button className="btn" disabled={busy} onClick={() => setConfirmDeleteId(null)}>
                  {t("historyCancel")}
                </button>
              )}
            </div>
          </div>
        ))}

        <div
          style={{
            display: "flex",
            justifyContent: "space-between",
            alignItems: "center",
            gap: 12,
            flexWrap: "wrap",
            borderTop: "1px solid var(--border)",
            paddingTop: 12,
          }}
        >
          <label style={{ display: "flex", alignItems: "center", gap: 8, fontSize: 13 }}>
            <input
              type="checkbox"
              checked={enabled}
              onChange={(e) => onEnabledChange(e.target.checked)}
            />
            {t("historyEnabled")}
          </label>
          <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
            <button
              className={confirmClear ? "btn btn--danger" : "btn"}
              disabled={busy}
              onClick={handleClear}
            >
              {confirmClear ? t("historyConfirmClear") : t("historyClearAll")}
            </button>
            {confirmClear && (
              <button className="btn" disabled={busy} onClick={() => setConfirmClear(false)}>
                {t("historyCancel")}
              </button>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
