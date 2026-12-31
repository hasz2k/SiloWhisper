//! Historia transkrypcji: lokalna baza SQLite (`history.sqlite3` w katalogu danych aplikacji)
//! z wyszukiwaniem pełnotekstowym FTS5. Tekst w indeksie jest „złożony” (małe litery, bez polskich znaków),
//! dzięki czemu „zolc” znajduje „Żółć”.

use crate::commands::transcribe::TranscriptSegment;
use anyhow::{anyhow, Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

const SCHEMA_VERSION: i64 = 4;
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
    /// Plik, z którego powstał tekst: do odsłuchu.
    pub audio_path: Option<String>,
}

/// Kolejność listy.
#[derive(serde::Deserialize, Clone, Copy, Default)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    #[default]
    Newest,
    /// Ostatnio otwierane; nieotwarty wpis liczy się od zapisania.
    Used,
    /// Bez wielkości liter i polskich znaków, tak jak w indeksie.
    Name,
}

impl Sort {
    fn sql(self) -> &'static str {
        match self {
            Sort::Newest => "t.created_at DESC, t.id DESC",
            Sort::Used => "COALESCE(t.opened_at, t.created_at) DESC, t.id DESC",
            Sort::Name => "f.file_name, t.created_at DESC, t.id DESC",
        }
    }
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
    /// Nazwy mówców wpisane przez użytkownika, po numerze mówcy.
    pub speaker_names: BTreeMap<u32, String>,
    /// Wynik rozpoznawania sprzed poprawek; brak, gdy użytkownik nic nie poprawił.
    pub original: Option<Original>,
    /// Plik nagrania; brak, gdy wpis jest starszy niż 0.6 albo pliku już nie ma.
    pub audio_path: Option<String>,
}

#[derive(serde::Serialize)]
pub struct Original {
    pub text: String,
    pub segments: Vec<TranscriptSegment>,
}

/// Poprawiona transkrypcja istniejącego wpisu.
#[derive(serde::Deserialize)]
pub struct HistoryUpdate {
    pub text: String,
    pub segments: Vec<TranscriptSegment>,
    pub speaker_names: BTreeMap<u32, String>,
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
    if version == SCHEMA_VERSION {
        return Ok(());
    }
    // Dwa polecenia mogą otworzyć bazę naraz: wersję czytamy ponownie już z blokadą zapisu.
    let tx = rusqlite::Transaction::new_unchecked(conn, rusqlite::TransactionBehavior::Immediate)?;
    let version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version < 1 {
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS transcripts (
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
             PRAGMA user_version = 1;",
        )?;
    }
    if version < 2 {
        tx.execute_batch(
            "ALTER TABLE transcripts ADD COLUMN original_text TEXT;
             ALTER TABLE transcripts ADD COLUMN original_segments_json TEXT;
             ALTER TABLE transcripts ADD COLUMN speaker_names_json TEXT NOT NULL DEFAULT '{}';
             CREATE TABLE notes (
                 transcript_id INTEGER PRIMARY KEY,
                 markdown TEXT NOT NULL,
                 ai_model TEXT,
                 updated_at INTEGER NOT NULL
             );
             PRAGMA user_version = 2;",
        )?;
    }
    if version < 3 {
        // Notatka jest w formacie edytora (JSON): Markdown gubił część treści.
        tx.execute_batch("ALTER TABLE notes RENAME COLUMN markdown TO content; PRAGMA user_version = 3;")?;
    }
    if version < 4 {
        tx.execute_batch(
            "ALTER TABLE transcripts ADD COLUMN opened_at INTEGER;
             ALTER TABLE transcripts ADD COLUMN audio_path TEXT;
             PRAGMA user_version = 4;",
        )?;
    }
    tx.commit()?;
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
        "INSERT INTO transcripts (created_at, file_name, language, model_id, duration_ms, text, segments_json, audio_path)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            created_at,
            entry.file_name,
            entry.language,
            entry.model_id,
            duration_ms,
            entry.text,
            segments_json,
            entry.audio_path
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

/// Zapisuje poprawki. Przy pierwszej zmianie tekstu odkłada oryginał, a powrót do niego go czyści.
/// Zwraca `false`, gdy wpisu nie ma (np. usunięty w trakcie edycji): niczego wtedy nie tworzy.
pub fn update_entry(conn: &mut Connection, id: i64, u: &HistoryUpdate) -> Result<bool> {
    let segments_json = serde_json::to_string(&u.segments)?;
    let names_json = serde_json::to_string(&u.speaker_names)?;
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let row: Option<(String, String)> = tx
        .query_row(
            "SELECT COALESCE(original_text, text), COALESCE(original_segments_json, segments_json)
             FROM transcripts WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((original_text, original_json)) = row else { return Ok(false) };
    // Zapis starszej wersji mógł mieć inny układ pól, więc porównujemy segmenty po ponownym zapisaniu.
    let normalized = serde_json::from_str::<Vec<TranscriptSegment>>(&original_json)
        .ok()
        .and_then(|s| serde_json::to_string(&s).ok());
    let original = if original_text == u.text && normalized.as_ref() == Some(&segments_json) {
        None
    } else {
        Some((original_text, original_json))
    };
    let (original_text, original_json) = original.unzip();
    tx.execute(
        "UPDATE transcripts SET text = ?2, segments_json = ?3, speaker_names_json = ?4,
             original_text = ?5, original_segments_json = ?6 WHERE id = ?1",
        params![id, u.text, segments_json, names_json, original_text, original_json],
    )?;
    tx.execute("UPDATE transcripts_fts SET text = ?2 WHERE rowid = ?1", params![id, fold_text(&u.text)])?;
    tx.commit()?;
    Ok(true)
}

/// Lista wpisów od najnowszych. Z `query` tylko te, które pasują (wszystkie słowa, także początki słów).
pub fn list_entries(conn: &Connection, query: Option<&str>, sort: Sort, limit: u32) -> Result<Vec<HistorySummary>> {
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
    let select = "SELECT t.id, t.created_at, t.file_name, t.language, t.model_id, t.duration_ms, t.text FROM transcripts t";
    let order = sort.sql();
    let rows: Vec<(HistorySummary, String)> = match query.and_then(build_fts_query) {
        Some(fts) => {
            let mut stmt = conn.prepare(&format!(
                "{select} JOIN transcripts_fts f ON f.rowid = t.id WHERE transcripts_fts MATCH ?1 ORDER BY {order} LIMIT ?2"
            ))?;
            let rows = stmt.query_map(params![fts, limit], map)?.collect::<rusqlite::Result<_>>()?;
            rows
        }
        None => {
            let mut stmt = conn.prepare(&format!(
                "{select} LEFT JOIN transcripts_fts f ON f.rowid = t.id ORDER BY {order} LIMIT ?1"
            ))?;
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
    // Uszkodzone segmenty nie blokują odczytu tekstu.
    let segments = |json: String| serde_json::from_str(&json).unwrap_or_default();
    let entry = conn
        .query_row(
            "SELECT id, created_at, file_name, language, model_id, text, segments_json,
                 speaker_names_json, original_text, original_segments_json, audio_path
             FROM transcripts WHERE id = ?1",
            params![id],
            |r| {
                let original_text: Option<String> = r.get(8)?;
                let original_json: Option<String> = r.get(9)?;
                Ok(HistoryEntry {
                    id: r.get(0)?,
                    created_at: r.get(1)?,
                    file_name: r.get(2)?,
                    language: r.get(3)?,
                    model_id: r.get(4)?,
                    text: r.get(5)?,
                    segments: segments(r.get(6)?),
                    speaker_names: serde_json::from_str(&r.get::<_, String>(7)?).unwrap_or_default(),
                    original: original_text
                        .zip(original_json)
                        .map(|(text, json)| Original { text, segments: segments(json) }),
                    audio_path: r.get::<_, Option<String>>(10)?.filter(|p| Path::new(p).is_file()),
                })
            },
        )
        .optional()?;
    Ok(entry)
}

/// Wczytuje wpis do okna i zapamiętuje, kiedy (kolejność „ostatnio używane”).
fn open_entry(conn: &Connection, id: i64, now: i64) -> Result<Option<HistoryEntry>> {
    conn.execute("UPDATE transcripts SET opened_at = ?2 WHERE id = ?1", params![id, now])?;
    get_entry(conn, id)
}

/// Notatka przy nagraniu.
#[derive(serde::Serialize, serde::Deserialize, Debug, PartialEq, Clone)]
pub struct Note {
    /// Dokument edytora (JSON) jako tekst.
    pub content: String,
    /// Modele AI, których tekst trafił do notatki; brak, gdy pisał tylko użytkownik.
    pub ai_model: Option<String>,
}

pub fn get_note(conn: &Connection, id: i64) -> Result<Option<Note>> {
    Ok(conn
        .query_row("SELECT content, ai_model FROM notes WHERE transcript_id = ?1", params![id], |r| {
            Ok(Note { content: r.get(0)?, ai_model: r.get(1)? })
        })
        .optional()?)
}

/// Zapisuje notatkę, a pustą (`None`) usuwa. Zwraca `false`, gdy wpisu już nie ma: spóźniony zapis niczego nie tworzy.
pub fn save_note(conn: &mut Connection, id: i64, note: Option<&Note>, now: i64) -> Result<bool> {
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let exists: bool = tx.query_row("SELECT EXISTS (SELECT 1 FROM transcripts WHERE id = ?1)", params![id], |r| r.get(0))?;
    if !exists {
        return Ok(false);
    }
    match note {
        Some(n) => tx.execute(
            "INSERT INTO notes (transcript_id, content, ai_model, updated_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (transcript_id) DO UPDATE SET content = ?2, ai_model = ?3, updated_at = ?4",
            params![id, n.content, n.ai_model, now],
        )?,
        None => tx.execute("DELETE FROM notes WHERE transcript_id = ?1", params![id])?,
    };
    tx.commit()?;
    Ok(true)
}

/// Usuwa jeden wpis. Zwraca `true`, gdy wpis istniał.
pub fn delete_entry(conn: &mut Connection, id: i64) -> Result<bool> {
    let tx = conn.transaction()?;
    let n = tx.execute("DELETE FROM transcripts WHERE id = ?1", params![id])?;
    tx.execute("DELETE FROM transcripts_fts WHERE rowid = ?1", params![id])?;
    tx.execute("DELETE FROM notes WHERE transcript_id = ?1", params![id])?;
    tx.commit()?;
    Ok(n > 0)
}

/// Usuwa całą historię i zwalnia miejsce na dysku.
pub fn clear_all(conn: &mut Connection) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM transcripts", [])?;
    tx.execute("DELETE FROM transcripts_fts", [])?;
    tx.execute("DELETE FROM notes", [])?;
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
    sort: Option<Sort>,
    limit: Option<u32>,
) -> Result<Vec<HistorySummary>, String> {
    with_db(app, move |conn| list_entries(conn, query.as_deref(), sort.unwrap_or_default(), limit.unwrap_or(DEFAULT_LIMIT))).await
}

#[tauri::command]
pub async fn history_get(app: AppHandle, id: i64) -> Result<HistoryEntry, String> {
    with_db(app, move |conn| open_entry(conn, id, now_ms())?.ok_or_else(|| anyhow!("Nie ma takiego wpisu w historii"))).await
}

#[tauri::command]
pub async fn history_update(app: AppHandle, id: i64, update: HistoryUpdate) -> Result<bool, String> {
    with_db(app, move |conn| update_entry(conn, id, &update)).await
}

#[tauri::command]
pub async fn note_get(app: AppHandle, id: i64) -> Result<Option<Note>, String> {
    with_db(app, move |conn| get_note(conn, id)).await
}

#[tauri::command]
pub async fn note_save(app: AppHandle, id: i64, note: Option<Note>) -> Result<bool, String> {
    with_db(app, move |conn| save_note(conn, id, note.as_ref(), now_ms())).await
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
            audio_path: None,
        }
    }

    #[test]
    fn add_list_get_roundtrip() {
        let mut c = mem();
        let a = add_entry(&mut c, &input("spotkanie.mp3", "Dzień dobry, faktura dla Kowalskiego."), 1000).unwrap();
        let b = add_entry(&mut c, &input("wykład.wav", "Zażółć gęślą jaźń."), 2000).unwrap();
        let all = list_entries(&c, None, Sort::Newest, 50).unwrap();
        assert_eq!(all.iter().map(|s| s.id).collect::<Vec<_>>(), vec![b, a]);
        assert_eq!(all[1].duration_ms, 4200);
        let e = get_entry(&c, a).unwrap().unwrap();
        assert_eq!(e.text, "Dzień dobry, faktura dla Kowalskiego.");
        assert_eq!(e.segments.len(), 1);
        assert!(get_entry(&c, 9999).unwrap().is_none());
    }

    #[test]
    fn list_order() {
        let mut c = mem();
        let z = add_entry(&mut c, &input("Żaba.mp3", "tekst"), 1000).unwrap();
        let b = add_entry(&mut c, &input("beta.mp3", "tekst"), 2000).unwrap();
        let a = add_entry(&mut c, &input("Alfa.mp3", "tekst"), 3000).unwrap();
        let ids = |c: &Connection, q: Option<&str>, s: Sort| list_entries(c, q, s, 50).unwrap().iter().map(|s| s.id).collect::<Vec<_>>();
        assert_eq!(ids(&c, None, Sort::Used), vec![a, b, z]);
        assert!(open_entry(&c, z, 4000).unwrap().is_some());
        for query in [None, Some("tekst")] {
            assert_eq!(ids(&c, query, Sort::Newest), vec![a, b, z]);
            assert_eq!(ids(&c, query, Sort::Used), vec![z, a, b]);
            assert_eq!(ids(&c, query, Sort::Name), vec![a, b, z]);
        }
        assert!(open_entry(&c, 9999, 1).unwrap().is_none());
    }

    #[test]
    fn audio_path_only_while_the_file_exists() {
        let mut c = mem();
        let file = tempfile::NamedTempFile::new().unwrap();
        let path = file.path().to_string_lossy().into_owned();
        let id = add_entry(&mut c, &HistoryEntryInput { audio_path: Some(path.clone()), ..input("a.wav", "tekst") }, 1).unwrap();
        assert_eq!(get_entry(&c, id).unwrap().unwrap().audio_path, Some(path));
        drop(file);
        assert_eq!(get_entry(&c, id).unwrap().unwrap().audio_path, None);
    }

    #[test]
    fn search_ignores_polish_letters_and_case() {
        let mut c = mem();
        let a = add_entry(&mut c, &input("a.mp3", "Żółć, gęślą jaźń. Łódź"), 1).unwrap();
        let b = add_entry(&mut c, &input("Faktura_Łukasz.mp3", "Inny tekst"), 2).unwrap();
        let ids = |q: &str| list_entries(&c, Some(q), Sort::Newest, 50).unwrap().iter().map(|s| s.id).collect::<Vec<_>>();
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
        assert_eq!(list_entries(&c, Some("pierwszy"), Sort::Newest, 50).unwrap().len(), 0);
        assert_eq!(list_entries(&c, None, Sort::Newest, 50).unwrap().iter().map(|s| s.id).collect::<Vec<_>>(), vec![b]);
        clear_all(&mut c).unwrap();
        assert!(list_entries(&c, None, Sort::Newest, 50).unwrap().is_empty());
        assert!(list_entries(&c, Some("drugi"), Sort::Newest, 50).unwrap().is_empty());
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

    fn update(text: &str) -> HistoryUpdate {
        HistoryUpdate { text: text.into(), segments: input("", text).segments, speaker_names: BTreeMap::new() }
    }

    #[test]
    fn upgrade_keeps_entries() {
        let c = Connection::open_in_memory().unwrap();
        // Baza z wersji 0.4.5–0.5.2.
        c.execute_batch(
            "CREATE TABLE transcripts (
                 id INTEGER PRIMARY KEY AUTOINCREMENT, created_at INTEGER NOT NULL, file_name TEXT NOT NULL,
                 language TEXT NOT NULL, model_id TEXT NOT NULL, duration_ms INTEGER NOT NULL,
                 text TEXT NOT NULL, segments_json TEXT NOT NULL);
             CREATE VIRTUAL TABLE transcripts_fts USING fts5(file_name, text, tokenize = 'unicode61 remove_diacritics 2');
             INSERT INTO transcripts VALUES (7, 1, 'a.mp3', 'pl', 'small', 500, 'Żółć',
                 '[{\"start_ms\":0,\"end_ms\":500,\"text\":\"Żółć\"}]');
             INSERT INTO transcripts_fts (rowid, file_name, text) VALUES (7, 'a.mp3', 'zolc');
             PRAGMA user_version = 1;",
        )
        .unwrap();
        migrate(&c).unwrap();
        migrate(&c).unwrap();
        let e = get_entry(&c, 7).unwrap().unwrap();
        assert_eq!((e.text.as_str(), e.segments.len()), ("Żółć", 1));
        assert!(e.original.is_none() && e.speaker_names.is_empty());
        assert_eq!(list_entries(&c, Some("zolc"), Sort::Newest, 5).unwrap().len(), 1);
    }

    /// Kopia prawdziwej bazy: `SILOWHISPER_HISTORY_COPY=plik cargo test real_copy -- --ignored`.
    #[test]
    #[ignore]
    fn real_copy_upgrades_without_changes() {
        let path = PathBuf::from(std::env::var("SILOWHISPER_HISTORY_COPY").unwrap());
        let rows = |c: &Connection| -> Vec<(i64, String, String)> {
            let mut stmt = c.prepare("SELECT id, text, segments_json FROM transcripts ORDER BY id").unwrap();
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap();
            rows.map(|r| r.unwrap()).collect()
        };
        let before = rows(&Connection::open(&path).unwrap());
        let mut c = open_db(&path).unwrap();
        assert_eq!(rows(&c), before);
        for (id, text, _) in &before {
            // Zapis bez zmian, jak po zmianie nazwy mówcy, nie może udawać poprawki.
            let e = get_entry(&c, *id).unwrap().unwrap();
            let u = HistoryUpdate { text: text.clone(), segments: e.segments, speaker_names: BTreeMap::new() };
            assert!(update_entry(&mut c, *id, &u).unwrap());
            assert!(get_entry(&c, *id).unwrap().unwrap().original.is_none(), "wpis {id}");
        }
        println!("wpisów: {}", before.len());
    }

    #[test]
    fn update_changes_text_search_and_keeps_original() {
        let mut c = mem();
        let id = add_entry(&mut c, &input("a.mp3", "faktura Kowalskiego"), 1).unwrap();
        assert!(update_entry(&mut c, id, &update("faktura Nowaka")).unwrap());
        assert!(update_entry(&mut c, id, &update("rachunek Nowaka")).unwrap());
        let e = get_entry(&c, id).unwrap().unwrap();
        assert_eq!(e.text, "rachunek Nowaka");
        assert_eq!(e.original.unwrap().text, "faktura Kowalskiego"); // pierwszy tekst, nie przedostatni
        assert_eq!(list_entries(&c, Some("rachunek"), Sort::Newest, 5).unwrap().len(), 1);
        assert!(list_entries(&c, Some("kowalskiego"), Sort::Newest, 5).unwrap().is_empty());
        assert_eq!(list_entries(&c, Some("a mp3"), Sort::Newest, 5).unwrap().len(), 1); // nazwa pliku nadal w indeksie
    }

    #[test]
    fn back_to_original_clears_it() {
        let mut c = mem();
        let id = add_entry(&mut c, &input("a.mp3", "pierwszy"), 1).unwrap();
        update_entry(&mut c, id, &update("drugi")).unwrap();
        update_entry(&mut c, id, &update("pierwszy")).unwrap();
        assert!(get_entry(&c, id).unwrap().unwrap().original.is_none());
    }

    #[test]
    fn names_alone_are_not_an_edit() {
        let mut c = mem();
        let id = add_entry(&mut c, &input("a.mp3", "tekst"), 1).unwrap();
        let mut u = update("tekst");
        u.speaker_names.insert(1, "Łucja".into());
        update_entry(&mut c, id, &u).unwrap();
        let e = get_entry(&c, id).unwrap().unwrap();
        assert!(e.original.is_none());
        assert_eq!(e.speaker_names[&1], "Łucja");
    }

    #[test]
    fn update_after_delete_returns_false() {
        let mut c = mem();
        let id = add_entry(&mut c, &input("a.mp3", "tekst"), 1).unwrap();
        delete_entry(&mut c, id).unwrap();
        assert!(!update_entry(&mut c, id, &update("inny")).unwrap());
        assert!(list_entries(&c, None, Sort::Newest, 5).unwrap().is_empty());
    }

    #[test]
    fn delete_removes_note() {
        let mut c = mem();
        let id = add_entry(&mut c, &input("a.mp3", "tekst"), 1).unwrap();
        c.execute("INSERT INTO notes VALUES (?1, 'x', NULL, 1)", params![id]).unwrap();
        delete_entry(&mut c, id).unwrap();
        assert_eq!(c.query_row("SELECT count(*) FROM notes", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    }

    #[test]
    fn new_database_opened_by_many_at_once() {
        let dir = std::env::temp_dir().join(format!("silowhisper-hist-race-{}", std::process::id()));
        for n in 0..20 {
            let path = dir.join(format!("{n}.sqlite3"));
            let threads: Vec<_> = (0..8)
                .map(|_| {
                    let path = path.clone();
                    std::thread::spawn(move || open_db(&path).map(|_| ()).map_err(|e| format!("{e:#}")))
                })
                .collect();
            for t in threads {
                assert_eq!(t.join().unwrap(), Ok(()));
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn open_db_creates_file() {
        let dir = std::env::temp_dir().join(format!("silowhisper-hist-{}", std::process::id()));
        let path = dir.join("sub").join("history.sqlite3");
        let mut c = open_db(&path).unwrap();
        add_entry(&mut c, &input("x.mp3", "tekst"), 1).unwrap();
        drop(c);
        let c = open_db(&path).unwrap();
        assert_eq!(list_entries(&c, None, Sort::Newest, 10).unwrap().len(), 1);
        drop(c);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn note_is_saved_replaced_and_removed_with_its_entry() {
        let mut c = mem();
        let id = add_entry(&mut c, &input("a.wav", "tekst"), 1).unwrap();
        let other = add_entry(&mut c, &input("b.wav", "tekst"), 2).unwrap();
        let note = |text: &str, ai: Option<&str>| Note { content: text.into(), ai_model: ai.map(Into::into) };
        assert_eq!(get_note(&c, id).unwrap(), None);
        assert!(save_note(&mut c, id, Some(&note("zażółć", None)), 5).unwrap());
        assert!(save_note(&mut c, id, Some(&note("nowa", Some("Bielik"))), 6).unwrap());
        assert!(save_note(&mut c, other, Some(&note("druga", None)), 7).unwrap());
        assert_eq!(get_note(&c, id).unwrap(), Some(note("nowa", Some("Bielik"))));
        assert!(save_note(&mut c, id, None, 8).unwrap());
        assert_eq!(get_note(&c, id).unwrap(), None);
        // Spóźniony zapis po usunięciu wpisu nie przywraca notatki.
        assert!(delete_entry(&mut c, other).unwrap());
        assert!(!save_note(&mut c, other, Some(&note("spóźniona", None)), 9).unwrap());
        assert_eq!(get_note(&c, other).unwrap(), None);
    }

    #[test]
    fn beta_schema_2_keeps_entries_and_gets_the_new_note_column() {
        let mut c = mem();
        c.execute_batch(
            "INSERT INTO transcripts (created_at, file_name, language, model_id, duration_ms, text, segments_json)
                 VALUES (1, 'a.wav', 'pl', 'small', 0, 'tekst', '[]');
             ALTER TABLE notes RENAME COLUMN content TO markdown;
             ALTER TABLE transcripts DROP COLUMN opened_at;
             ALTER TABLE transcripts DROP COLUMN audio_path;
             PRAGMA user_version = 2;",
        )
        .unwrap();
        migrate(&c).unwrap();
        assert_eq!(list_entries(&c, None, Sort::Newest, 10).unwrap().len(), 1);
        assert!(save_note(&mut c, 1, Some(&Note { content: "{}".into(), ai_model: None }), 1).unwrap());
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
