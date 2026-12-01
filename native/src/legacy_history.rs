//! Read-only source for the retired clipboard database. No schema upgrades,
//! retention, or orphan cleanup may run against this connection.
use crate::{
    protocol::{valid_hash, HistoryItem, Result, Settings, MAX_PNG_BYTES},
    store::{database_error, item, safe_file, FIELDS},
};
use rusqlite::{Connection, OpenFlags};
use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    time::Duration,
};

pub(crate) struct LegacyHistory {
    db: Connection,
    images: PathBuf,
    pub settings: Settings,
}

fn directory(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(stat) if !stat.is_symlink() && stat.is_dir() => Ok(true),
        Ok(_) => Err("invalidPath".into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err("storageIo".into()),
    }
}

impl LegacyHistory {
    pub(crate) fn open(root: &Path) -> Result<Option<Self>> {
        let root = fs::canonicalize(root).map_err(|_| "invalidDataDir")?;
        let legacy = root.join("clipboard");
        let db = legacy.join("history.sqlite3");
        if !directory(&legacy)? || !safe_file(&db)? {
            return Ok(None);
        }
        safe_file(&legacy.join("history.sqlite3-wal"))?;
        safe_file(&legacy.join("history.sqlite3-shm"))?;
        safe_file(&legacy.join("history.sqlite3-journal"))?;
        let db = Connection::open_with_flags(
            db,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )
        .map_err(database_error)?;
        db.busy_timeout(Duration::from_secs(1))
            .map_err(database_error)?;
        let version: u64 = db
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(database_error)?;
        if version != 1 {
            return Err("unsupportedDatabaseVersion".into());
        }
        let check: String = db
            .query_row("PRAGMA quick_check", [], |r| r.get(0))
            .map_err(database_error)?;
        if check != "ok" {
            return Err("databaseCorrupt".into());
        }
        let settings = db.query_row("SELECT max_entries,retention_days,max_bytes,paused FROM settings WHERE singleton=1", [], |row| {
            Ok(Settings { max_entries:row.get(0)?,retention_days:row.get(1)?,max_bytes:row.get(2)?,paused:row.get(3)? })
        }).map_err(database_error)?;
        settings
            .updated(serde_json::json!({}))
            .map_err(|_| "databaseCorrupt")?;
        Ok(Some(Self {
            db,
            images: legacy.join("images"),
            settings,
        }))
    }

    pub(crate) fn visit(
        &self,
        mut apply: impl FnMut(HistoryItem, Option<String>) -> Result<()>,
    ) -> Result<()> {
        let mut query = self
            .db
            .prepare(&format!("SELECT {FIELDS},text FROM history ORDER BY id"))
            .map_err(database_error)?;
        let rows = query
            .query_map([], |r| Ok((item(r)?, r.get(11)?)))
            .map_err(database_error)?;
        for row in rows {
            let (item, text) = row.map_err(database_error)?;
            apply(item, text)?;
        }
        Ok(())
    }

    pub(crate) fn png(&self, hash: &str) -> Result<Vec<u8>> {
        if !valid_hash(hash) {
            return Err("invalidHash".into());
        }
        let file = self.images.join(format!("{hash}.png"));
        if !directory(&self.images)? || !safe_file(&file)? {
            return Err("imageMissing".into());
        }
        let mut bytes = Vec::new();
        File::open(file)
            .map_err(|_| "storageIo")?
            .take(MAX_PNG_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "storageIo")?;
        Ok(bytes)
    }
}
