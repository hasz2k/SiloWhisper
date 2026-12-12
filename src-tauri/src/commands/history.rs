//! Historia transkrypcji: lokalna baza SQLite (`history.sqlite3` w katalogu danych aplikacji)
//! z wyszukiwaniem pełnotekstowym FTS5. Tekst w indeksie jest „złożony” (małe litery, bez polskich znaków),
//! dzięki czemu „zolc” znajduje „Żółć”.

use crate::commands::transcribe::TranscriptSegment;
use anyhow::{anyhow, Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

const SCHEMA_VERSION: i64 = 1;
const SNIPPET_CHARS: usize = 160;
const DEFAULT_LIMIT: u32 = 200;
const MAX_LIMIT: u32 = 1000;

#[derive(serde::Deserialize)]
pub struct HistoryEntryInput {
    pub file_name: String,
    pub language: String,
    pub model_id: String,
    pub text: String,
    pub segments: Vec<TranscriptSegment>,
}

#[derive(serde::Serialize, Debug, PartialEq)]
pub struct HistorySummary {
    pub id: i64,
    /// Czas zapisu w milisekundach od 1970-01-01 (UTC).
    pub created_at: i64,
    pub file_name: String,
    pub language: String,
    pub model_id: String,
    pub duration_ms: i64,
    /// Początek tekstu (do 160 znaków) do pokazania na liście.
    pub snippet: String,
}

#[derive(serde::Serialize)]
pub struct HistoryEntry {
    pub id: i64,
    pub created_at: i64,
    pub file_name: String,
    pub language: String,
    pub model_id: String,
    pub text: String,
    pub segments: Vec<TranscriptSegment>,
}

/// Małe litery i polskie znaki zamienione na łacińskie (ą→a, ł→l, ż→z…), do indeksu i zapytań.
pub fn fold_text(s: &str) -> String {
    let mut result = String::new();
    for c in s.chars().flat_map(|c| c.to_lowercase()) {
        match c {
            'ą' => result.push('a'),
            'ć' => result.push('c'),
            'ę' => result.push('e'),
            'ł' => result.push('l'),
            'ń' => result.push('n'),
            'ó' => result.push('o'),
            'ś' => result.push('s'),
            'ź' => result.push('z'),
            'ż' => result.push('z'),
            // Znaki łączące (tekst w NFD, np. nazwy plików z macOS): „z” + kropka = „ż” → „z”.
            '\u{0300}'..='\u{036F}' => {}
            _ => result.push(c),
        }
    }
    result
}

/// Zapytanie FTS5 z tekstu użytkownika: każde słowo w cudzysłowie z `*` (początek słowa), wszystkie muszą pasować.
/// Zostają tylko litery i cyfry, więc składnia FTS5 (OR, NEAR, cudzysłowy) z wpisanego tekstu nie działa.
pub fn build_fts_query(q: &str) -> Option<String> {
    let normalized = fold_text(q);
    let mut words = Vec::new();
    let mut current_word = String::new();

    for c in normalized.chars() {
        if c.is_alphanumeric() {
            current_word.push(c);
        } else {
            if !current_word.is_empty() {
                words.push(current_word.clone());
                current_word.clear();
            }
        }
    }
    if !current_word.is_empty() {
        words.push(current_word);
    }

    words.truncate(10);
    if words.is_empty() {
        return None;
    }

    let query = words.iter().map(|w| format!("\"{}\"*", w)).collect::<Vec<_>>().join(" ");
    Some(query)
}

fn db_path(app: &AppHandle) -> Result<PathBuf> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| anyhow!("Brak app_data_dir: {e}"))?;
    Ok(dir.join("history.sqlite3"))
}

/// Otwiera bazę (tworzy katalog i plik, jeśli ich nie ma) i zakłada tabele.
pub fn open_db(path: &Path) -> Result<Connection> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("Nie można utworzyć {}", dir.display()))?;
    }
    let conn = Connection::open(path).with_context(|| format!("Nie można otworzyć {}", path.display()))?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    migrate(&conn)?;
    Ok(conn)
}

fn migrate(conn: &Connection) -> Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version > SCHEMA_VERSION {
        return Err(anyhow!(
            "Baza historii pochodzi z nowszej wersji aplikacji (schemat {version}). Zaktualizuj SiloWhisper."
        ));
    }
    if version < 1 {
        conn.execute_batch(
            "BEGIN;
             CREATE TABLE IF NOT EXISTS transcripts (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 created_at INTEGER NOT NULL,
                 file_name TEXT NOT NULL,
                 language TEXT NOT NULL,
                 model_id TEXT NOT NULL,
                 duration_ms INTEGER NOT NULL,
                 text TEXT NOT NULL,
                 segments_json TEXT NOT NULL
             );
             CREATE VIRTUAL TABLE IF NOT EXISTS transcripts_fts USING fts5(
                 file_name, text, tokenize = 'unicode61 remove_diacritics 2'
             );
             PRAGMA user_version = 1;
             COMMIT;",
        )?;
    }
    Ok(())
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn snippet(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= SNIPPET_CHARS {
        flat
    } else {
        let cut: String = flat.chars().take(SNIPPET_CHARS).collect();
        format!("{}…", cut.trim_end())
    }
}

pub fn add_entry(conn: &mut Connection, entry: &HistoryEntryInput, created_at: i64) -> Result<i64> {
    let duration_ms = entry.segments.iter().map(|s| s.end_ms).max().unwrap_or(0) as i64;
    let segments_json = serde_json::to_string(&entry.segments)?;
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO transcripts (created_at, file_name, language, model_id, duration_ms, text, segments_json)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            created_at,
            entry.file_name,
            entry.language,
            entry.model_id,
            duration_ms,
            entry.text,
            segments_json
        ],
    )?;
    let id = tx.last_insert_rowid();
    tx.execute(
        "INSERT INTO transcripts_fts (rowid, file_name, text) VALUES (?1, ?2, ?3)",
        params![id, fold_text(&entry.file_name), fold_text(&entry.text)],
    )?;
    tx.commit()?;
    Ok(id)
}

/// Lista wpisów od najnowszych. Z `query` tylko te, które pasują (wszystkie słowa, także początki słów).
pub fn list_entries(conn: &Connection, query: Option<&str>, limit: u32) -> Result<Vec<HistorySummary>> {
    let limit = limit.clamp(1, MAX_LIMIT) as i64;
    let map = |r: &rusqlite::Row| -> rusqlite::Result<(HistorySummary, String)> {
        Ok((
            HistorySummary {
                id: r.get(0)?,
                created_at: r.get(1)?,
                file_name: r.get(2)?,
                language: r.get(3)?,
                model_id: r.get(4)?,
                duration_ms: r.get(5)?,
                snippet: String::new(),
            },
            r.get(6)?,
        ))
    };
    let rows: Vec<(HistorySummary, String)> = match query.and_then(build_fts_query) {
        Some(fts) => {
            let mut stmt = conn.prepare(
                "SELECT t.id, t.created_at, t.file_name, t.language, t.model_id, t.duration_ms, t.text
                 FROM transcripts t JOIN transcripts_fts f ON f.rowid = t.id
                 WHERE transcripts_fts MATCH ?1
                 ORDER BY t.created_at DESC, t.id DESC LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![fts, limit], map)?.collect::<rusqlite::Result<_>>()?;
            rows
        }
        None => {
            let mut stmt = conn.prepare(
                "SELECT id, created_at, file_name, language, model_id, duration_ms, text
                 FROM transcripts ORDER BY created_at DESC, id DESC LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![limit], map)?.collect::<rusqlite::Result<_>>()?;
            rows
        }
    };
    Ok(rows
        .into_iter()
        .map(|(mut s, text)| {
            s.snippet = snippet(&text);
            s
        })
        .collect())
}

pub fn get_entry(conn: &Connection, id: i64) -> Result<Option<HistoryEntry>> {
    let row = conn
        .query_row(
            "SELECT id, created_at, file_name, language, model_id, text, segments_json
             FROM transcripts WHERE id = ?1",
            params![id],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                ))
            },
        )
        .optional()?;
    let Some((id, created_at, file_name, language, model_id, text, segments_json)) = row else {
        return Ok(None);
    };
    // Uszkodzone segmenty nie blokują odczytu tekstu.
    let segments = serde_json::from_str(&segments_json).unwrap_or_default();
    Ok(Some(HistoryEntry { id, created_at, file_name, language, model_id, text, segments }))
}

/// Usuwa jeden wpis. Zwraca `true`, gdy wpis istniał.
pub fn delete_entry(conn: &mut Connection, id: i64) -> Result<bool> {
    let tx = conn.transaction()?;
    let n = tx.execute("DELETE FROM transcripts WHERE id = ?1", params![id])?;
    tx.execute("DELETE FROM transcripts_fts WHERE rowid = ?1", params![id])?;
    tx.commit()?;
    Ok(n > 0)
}

/// Usuwa całą historię i zwalnia miejsce na dysku.
pub fn clear_all(conn: &mut Connection) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM transcripts", [])?;
    tx.execute("DELETE FROM transcripts_fts", [])?;
    tx.commit()?;
    conn.execute_batch("VACUUM")?;
    Ok(())
}

async fn with_db<T, F>(app: AppHandle, f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce(&mut Connection) -> Result<T> + Send + 'static,
{
    tokio::task::spawn_blocking(move || -> Result<T> {
        let mut conn = open_db(&db_path(&app)?)?;
        f(&mut conn)
    })
    .await
    .map_err(|e| format!("Błąd zadania historii: {e}"))?
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn history_add(app: AppHandle, entry: HistoryEntryInput) -> Result<i64, String> {
    with_db(app, move |conn| add_entry(conn, &entry, now_ms())).await
}

#[tauri::command]
pub async fn history_list(
    app: AppHandle,
    query: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<HistorySummary>, String> {
    with_db(app, move |conn| list_entries(conn, query.as_deref(), limit.unwrap_or(DEFAULT_LIMIT))).await
}

#[tauri::command]
pub async fn history_get(app: AppHandle, id: i64) -> Result<HistoryEntry, String> {
    with_db(app, move |conn| get_entry(conn, id)?.ok_or_else(|| anyhow!("Nie ma takiego wpisu w historii"))).await
}

#[tauri::command]
pub async fn history_delete(app: AppHandle, id: i64) -> Result<bool, String> {
    with_db(app, move |conn| delete_entry(conn, id)).await
}

#[tauri::command]
pub async fn history_clear(app: AppHandle) -> Result<(), String> {
    with_db(app, clear_all).await
}

#[cfg(test)]
mod db_tests {
    use super::*;

    fn mem() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        migrate(&conn).unwrap();
        conn
    }

    fn input(name: &str, text: &str) -> HistoryEntryInput {
        HistoryEntryInput {
            file_name: name.into(),
            language: "pl".into(),
            model_id: "small".into(),
            text: text.into(),
            segments: vec![TranscriptSegment { start_ms: 0, end_ms: 4200, text: text.into(), words: vec![], speaker: None, track: None }],
        }
    }

    #[test]
    fn add_list_get_roundtrip() {
        let mut c = mem();
        let a = add_entry(&mut c, &input("spotkanie.mp3", "Dzień dobry, faktura dla Kowalskiego."), 1000).unwrap();
        let b = add_entry(&mut c, &input("wykład.wav", "Zażółć gęślą jaźń."), 2000).unwrap();
        let all = list_entries(&c, None, 50).unwrap();
        assert_eq!(all.iter().map(|s| s.id).collect::<Vec<_>>(), vec![b, a]);
        assert_eq!(all[1].duration_ms, 4200);
        let e = get_entry(&c, a).unwrap().unwrap();
        assert_eq!(e.text, "Dzień dobry, faktura dla Kowalskiego.");
        assert_eq!(e.segments.len(), 1);
        assert!(get_entry(&c, 9999).unwrap().is_none());
    }

    #[test]
    fn search_ignores_polish_letters_and_case() {
        let mut c = mem();
        let a = add_entry(&mut c, &input("a.mp3", "Żółć, gęślą jaźń. Łódź"), 1).unwrap();
        let b = add_entry(&mut c, &input("Faktura_Łukasz.mp3", "Inny tekst"), 2).unwrap();
        let ids = |q: &str| list_entries(&c, Some(q), 50).unwrap().iter().map(|s| s.id).collect::<Vec<_>>();
        assert_eq!(ids("zolc"), vec![a]);
        assert_eq!(ids("ŻÓŁĆ lodz"), vec![a]);
        assert_eq!(ids("gesl"), vec![a]); // początek słowa
        assert_eq!(ids("lukasz"), vec![b]); // nazwa pliku
        assert!(ids("zolc inny").is_empty()); // wszystkie słowa muszą pasować
        assert_eq!(ids("   ").len(), 2); // puste zapytanie = wszystko
        assert_eq!(ids("\"OR* NEAR("), Vec::<i64>::new()); // znaki specjalne FTS nie psują zapytania
    }

    #[test]
    fn delete_and_clear() {
        let mut c = mem();
        let a = add_entry(&mut c, &input("a.mp3", "pierwszy tekst"), 1).unwrap();
        let b = add_entry(&mut c, &input("b.mp3", "drugi tekst"), 2).unwrap();
        assert!(delete_entry(&mut c, a).unwrap());
        assert!(!delete_entry(&mut c, a).unwrap());
        assert_eq!(list_entries(&c, Some("pierwszy"), 50).unwrap().len(), 0);
        assert_eq!(list_entries(&c, None, 50).unwrap().iter().map(|s| s.id).collect::<Vec<_>>(), vec![b]);
        clear_all(&mut c).unwrap();
        assert!(list_entries(&c, None, 50).unwrap().is_empty());
        assert!(list_entries(&c, Some("drugi"), 50).unwrap().is_empty());
    }

    #[test]
    fn snippet_is_short_and_flat() {
        assert_eq!(snippet("a\n\n b"), "a b");
        let long = "ż".repeat(500);
        let s = snippet(&long);
        assert_eq!(s.chars().count(), SNIPPET_CHARS + 1);
        assert!(s.ends_with('…'));
    }

    #[test]
    fn migrate_twice_and_reject_newer_schema() {
        let c = mem();
        migrate(&c).unwrap();
        c.execute_batch("PRAGMA user_version = 99").unwrap();
        assert!(migrate(&c).is_err());
    }

    #[test]
    fn open_db_creates_file() {
        let dir = std::env::temp_dir().join(format!("silowhisper-hist-{}", std::process::id()));
        let path = dir.join("sub").join("history.sqlite3");
        let mut c = open_db(&path).unwrap();
        add_entry(&mut c, &input("x.mp3", "tekst"), 1).unwrap();
        drop(c);
        let c = open_db(&path).unwrap();
        assert_eq!(list_entries(&c, None, 10).unwrap().len(), 1);
        drop(c);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[cfg(test)]
mod fold_tests {
    use super::*;

    #[test]
    fn test_fold_text() {
        assert_eq!(fold_text("Żółć GĘŚLĄ Łódź"), "zolc gesla lodz");
    }

    #[test]
    fn nfd_text_folds_like_nfc() {
        // "Żółć" zapisane w NFD: Z + kropka, o + kreska, ł, c + kreska
        let nfd = "Z\u{0307}o\u{0301}\u{0142}c\u{0301}";
        assert_eq!(fold_text(nfd), "zolc");
        assert_eq!(build_fts_query(nfd), Some("\"zolc\"*".to_string()));
    }

    #[test]
    fn test_build_fts_query_empty() {
        assert_eq!(build_fts_query(""), None);
        assert_eq!(build_fts_query("  !!! "), None);
    }

    #[test]
    fn test_build_fts_query_single() {
        assert_eq!(build_fts_query("Żółć"), Some("\"zolc\"*".to_string()));
    }

    #[test]
    fn test_build_fts_query_multiple() {
        assert_eq!(build_fts_query("faktura, Kowalski"), Some("\"faktura\"* \"kowalski\"*".to_string()));
    }

    #[test]
    fn test_build_fts_query_special_chars() {
        assert_eq!(build_fts_query("a\"b OR c"), Some("\"a\"* \"b\"* \"or\"* \"c\"*".to_string()));
    }

    #[test]
    fn test_build_fts_query_limit() {
        let input = "word1 word2 word3 word4 word5 word6 word7 word8 word9 word10 word11 word12 word13 word14 word15";
        let result = build_fts_query(input);
        assert_eq!(result, Some("\"word1\"* \"word2\"* \"word3\"* \"word4\"* \"word5\"* \"word6\"* \"word7\"* \"word8\"* \"word9\"* \"word10\"*".to_string()));
    }
}
