//! Owns recency, pinning and retention. Only this module knows the database layout.
mod storage;
#[cfg(test)]
mod tests;

use crate::clip::Clip;
use rusqlite::Connection;
pub use rusqlite::Result;
use std::path::Path;

const CAPACITY: usize = 100;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct EntryId(i64);

pub struct Entry {
    pub id: EntryId,
    pub pinned: bool,
    pub copied_at: i64,
    pub clip: Clip,
}

pub struct History {
    db: Connection,
}

impl History {
    pub fn open(path: &Path) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    /// Re-copying a pinned item preserves its identity and pin.
    pub fn record(&mut self, clip: &Clip) -> Result<()> {
        if matches!(clip, Clip::Text(text) if text.trim().is_empty()) {
            return Ok(());
        }
        let tx = self.db.transaction()?;
        storage::record(&tx, clip)?;
        storage::trim(&tx, CAPACITY)?;
        tx.commit()
    }

    pub fn toggle_pin(&mut self, id: EntryId) -> Result<()> {
        let tx = self.db.transaction()?;
        tx.execute(
            "UPDATE history SET pinned = NOT pinned WHERE id = ?",
            [id.0],
        )?;
        storage::trim(&tx, CAPACITY)?;
        tx.commit()
    }

    pub fn remove(&self, id: EntryId) -> Result<()> {
        self.db
            .execute("DELETE FROM history WHERE id = ?", [id.0])?;
        Ok(())
    }

    pub fn clear_recent(&self) -> Result<()> {
        self.db
            .execute("DELETE FROM history WHERE NOT pinned", [])?;
        self.db.execute_batch("PRAGMA incremental_vacuum")
    }
}
