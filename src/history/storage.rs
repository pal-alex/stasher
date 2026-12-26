use super::{Clip, Entry, EntryId, History};
use rusqlite::{params, types::ValueRef, Connection, Result, ToSql};

impl History {
    pub(super) fn init(db: Connection) -> Result<Self> {
        // SQLite's storage class discriminates text from image bytes. A new copy
        // changes its position even if several copies share a wall-clock tick.
        db.execute_batch(
            "PRAGMA auto_vacuum = INCREMENTAL;
             PRAGMA secure_delete = ON;
             CREATE TABLE IF NOT EXISTS history (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 value ANY NOT NULL CHECK(typeof(value) IN ('text','blob')),
                 copied_at INTEGER NOT NULL,
                 position INTEGER NOT NULL,
                 pinned INTEGER NOT NULL DEFAULT 0 CHECK(pinned IN (0,1))
             ) STRICT;
             CREATE INDEX IF NOT EXISTS size ON history(length(CAST(value AS BLOB)));",
        )?;
        Ok(Self { db })
    }

    pub fn content(&self, id: EntryId) -> Result<Clip> {
        self.db
            .query_row("SELECT value FROM history WHERE id=?", [id.0], |row| {
                content(row, 0)
            })
    }

    pub fn entries(&self) -> Result<Vec<Entry>> {
        let mut query = self.db.prepare(
            "SELECT id, pinned, copied_at, value FROM history ORDER BY pinned DESC, position DESC",
        )?;
        let rows = query.query_map([], |row| {
            let clip = content(row, 3)?;
            Ok(Entry {
                id: EntryId(row.get(0)?),
                pinned: row.get(1)?,
                copied_at: row.get(2)?,
                clip,
            })
        })?;
        rows.collect()
    }
}

pub(super) fn record(tx: &Connection, clip: &Clip) -> Result<()> {
    let value: &dyn ToSql = match clip {
        Clip::Text(text) => text,
        Clip::Png(bytes) => bytes,
    };
    // Index the length, compare the actual payload. No duplicate image index
    // and no hash collisions between an image and a pasted string.
    let position: i64 = tx.query_row(
        "SELECT COALESCE(MAX(position),0)+1 FROM history",
        [],
        |row| row.get(0),
    )?;
    let changed = tx.execute(
        "UPDATE history SET copied_at=unixepoch(), position=?2
         WHERE length(CAST(value AS BLOB))=length(CAST(?1 AS BLOB)) AND value=?1",
        params![value, position],
    )?;
    if changed == 0 {
        tx.execute(
            "INSERT INTO history(value,copied_at,position) VALUES(?,unixepoch(),?)",
            params![value, position],
        )?;
    }
    Ok(())
}

pub(super) fn trim(tx: &Connection, limit: usize) -> Result<()> {
    tx.execute(
        "DELETE FROM history WHERE id IN
         (SELECT id FROM history WHERE NOT pinned ORDER BY position DESC LIMIT -1 OFFSET ?)",
        [limit],
    )?;
    Ok(())
}

fn content(row: &rusqlite::Row, index: usize) -> Result<Clip> {
    match row.get_ref(index)? {
        ValueRef::Blob(bytes) => Ok(Clip::Png(bytes.to_owned())),
        _ => Ok(Clip::Text(row.get(index)?)),
    }
}
