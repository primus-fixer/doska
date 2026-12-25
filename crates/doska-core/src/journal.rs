//! Журнал «Что делал Claude»: что посмотрел, что искал, что записал. Хранится на этом компьютере и никуда не уходит; последние
//! 500 обращений, очищается в настройках. Записанное возвращается прямо отсюда — и после перезапуска «Доски».

use crate::edit::Change;
use crate::{text, Res};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

/// Сколько обращений хранить.
const KEEP: i64 = 500;

pub(crate) const TABLE: &str = "
    CREATE TABLE IF NOT EXISTS claude_log (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        at INTEGER NOT NULL,
        text TEXT NOT NULL,
        change TEXT,
        undone INTEGER NOT NULL DEFAULT 0
    );";

/// Обращение Claude.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub id: i64,
    /// Когда: секунды Unix.
    pub at: i64,
    /// «записал «созвон» — 25 декабря, 15:00»
    pub text: String,
    /// Что-то записано: это можно вернуть.
    pub wrote: bool,
    pub undone: bool,
}

/// Записывает обращение; старше последних [`KEEP`] — стирает.
pub fn add(db: &Connection, at: i64, words: &str, change: Option<&Change>) -> Res<Entry> {
    let change = change.filter(|c| !c.is_empty()).map(serde_json::to_string).transpose().map_err(text)?;
    db.execute("INSERT INTO claude_log (at, text, change) VALUES (?1, ?2, ?3)", params![at, words, change]).map_err(text)?;
    let id = db.last_insert_rowid();
    db.execute("DELETE FROM claude_log WHERE id <= ?1", [id - KEEP]).map_err(text)?;
    Ok(Entry { id, at, text: words.into(), wrote: change.is_some(), undone: false })
}

/// Последние обращения, новые первыми; `before` — раньше этого.
pub fn recent(db: &Connection, before: Option<i64>, limit: u32) -> Res<Vec<Entry>> {
    let mut st = db.prepare("SELECT id, at, text, change IS NOT NULL, undone FROM claude_log WHERE id < ?1 ORDER BY id DESC LIMIT ?2").map_err(text)?;
    let rows = st.query_map(params![before.unwrap_or(i64::MAX), limit], |r| Ok(Entry { id: r.get(0)?, at: r.get(1)?, text: r.get(2)?, wrote: r.get(3)?, undone: r.get(4)? }));
    rows.and_then(Iterator::collect).map_err(text)
}

/// Что записано обращением: по этому оно возвращается.
pub fn change(db: &Connection, id: i64) -> Res<Option<Change>> {
    let found: Option<Option<String>> = db.query_row("SELECT change FROM claude_log WHERE id = ?1", [id], |r| r.get(0)).optional().map_err(text)?;
    found.flatten().map(|c| serde_json::from_str(&c).map_err(text)).transpose()
}

/// Действие вернули — отсюда, кнопкой в сообщении или Ctrl+Z.
pub fn returned(db: &Connection, change: &Change) -> Res<()> {
    let change = serde_json::to_string(change).map_err(text)?;
    db.execute("UPDATE claude_log SET undone = 1 WHERE change = ?1", [change]).map(|_| ()).map_err(text)
}

pub fn clear(db: &Connection) -> Res<()> {
    db.execute("DELETE FROM claude_log", []).map(|_| ()).map_err(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_requests_are_kept() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(TABLE).unwrap();
        for i in 0..510 {
            add(&db, i, &format!("искал «{i}»"), None).unwrap();
        }
        let page = recent(&db, None, 3).unwrap();
        assert_eq!(page.iter().map(|e| e.text.as_str()).collect::<Vec<_>>(), ["искал «509»", "искал «508»", "искал «507»"]);
        assert_eq!(recent(&db, Some(page[2].id), 2).unwrap()[0].text, "искал «506»");
        assert_eq!(recent(&db, None, 1000).unwrap().len(), 500);
        assert!(!add(&db, 1, "ничего не поменял", Some(&Change::default())).unwrap().wrote);
        assert_eq!((change(&db, page[0].id).unwrap(), change(&db, 99_999).unwrap()), (None, None));
        clear(&db).unwrap();
        assert!(recent(&db, None, 10).unwrap().is_empty());
    }
}
