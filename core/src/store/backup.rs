//! All data in one file, and back.
//!
//! A backup is a database like any other, so it can also be opened directly.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rusqlite::backup::{Backup, StepResult};
use rusqlite::{Connection, ErrorCode, OpenFlags};

use super::{MIGRATIONS, PATIENCE, Store, check_owner, today};
use crate::error::{Error, Result};

/// Where OpenAVA keeps the copies it makes by itself, beside the database.
const FOLDER: &str = "Sicherungen";
pub const ENDING: &str = "openava";

impl Store {
    /// Writes everything into one file. What was there before is only replaced by a complete backup.
    pub fn back_up(&self, target: &Path) -> Result<()> {
        copy_to(&self.conn, target).map_err(Error::BackupFailed)
    }

    /// Reads a backup, also one of an earlier version, and checks that it is whole. The file is left as it is.
    pub fn read_backup(file: &Path) -> Result<Self> {
        // What SQLite says if pages, tables or columns are not what they should be.
        let damaged = |error: Error| match &error {
            Error::Database(e) => match e.sqlite_error_code() {
                Some(ErrorCode::DatabaseCorrupt | ErrorCode::ConstraintViolation | ErrorCode::Unknown) => {
                    Error::DamagedBackup
                }
                _ => error,
            },
            _ => error,
        };
        let source = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        source.busy_timeout(PATIENCE)?;
        // An empty file could be opened, but nobody has saved anything in it.
        if check_owner(&source).map_err(damaged)? == 0 {
            return Err(Error::NotOpenAva);
        }
        // A temporary database, which SQLite deletes by itself.
        let mut copy = Connection::open("")?;
        copy_all(&source, &mut copy).map_err(damaged)?;
        let store = Self::prepare(copy, None).map_err(damaged)?;
        if store.is_whole().map_err(damaged)? { Ok(store) } else { Err(Error::DamagedBackup) }
    }

    /// Replaces everything by what is in the backup. Returns where the data so far were put, if there were any.
    pub fn restore(&mut self, backup: &Self) -> Result<Option<PathBuf>> {
        let any = "SELECT EXISTS (SELECT 1 FROM projects) OR EXISTS (SELECT 1 FROM catalog_entries)
                       OR EXISTS (SELECT 1 FROM company)";
        let kept = match file_of(&self.conn) {
            Some(file) if self.conn.query_row(any, [], |row| row.get(0))? => {
                Some(keep_copy(&self.conn, &file, "vor dem Wiederherstellen").map_err(Error::BackupFailed)?)
            }
            _ => None,
        };
        copy_all(&backup.conn, &mut self.conn)?;
        Ok(kept)
    }

    /// Whether nothing is damaged, missing or added.
    fn is_whole(&self) -> Result<bool> {
        let faults = |sql: &str| self.conn.prepare(sql)?.exists([]);
        let tables = |conn: &Connection| -> rusqlite::Result<Vec<String>> {
            let sql = "SELECT concat_ws(' ', s.type, s.name, s.tbl_name, c.name)
                       FROM sqlite_schema s LEFT JOIN pragma_table_info(s.name) c
                       WHERE s.name NOT LIKE 'sqlite_stat%' ORDER BY 1";
            conn.prepare(sql)?.query_map([], |row| row.get(0))?.collect()
        };
        Ok(!faults("SELECT 1 FROM pragma_integrity_check WHERE integrity_check <> 'ok'")?
            && !faults("SELECT 1 FROM pragma_foreign_key_check")?
            && tables(&self.conn)? == tables(&Self::open_in_memory()?.conn)?)
    }
}

/// Before a new version changes the format of the file, a copy in the old one is put aside.
pub(super) fn before_upgrade(conn: &Connection, file: &Path) -> Result<()> {
    let version = check_owner(conn)?;
    if version == 0 || version == MIGRATIONS.len() {
        return Ok(());
    }
    keep_copy(conn, file, "vor der Umstellung").map(|_| ()).map_err(Error::NoCopyBeforeUpgrade)
}

/// The file of a database, unless it is in memory.
fn file_of(conn: &Connection) -> Option<PathBuf> {
    conn.path().filter(|path| !path.is_empty()).map(PathBuf::from)
}

/// Makes a copy beside the database, such as `Sicherungen/openava 2027-01-31 vor der Umstellung.openava`.
fn keep_copy(conn: &Connection, file: &Path, reason: &str) -> Result<PathBuf, String> {
    let folder = file.with_file_name(FOLDER);
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let name = file.file_stem().unwrap_or_default().to_string_lossy();
    let name = format!("{name} {} {reason}", today(conn).map_err(|e| e.to_string())?);
    // Never over an earlier one.
    let numbered = (2..).map(|n| format!("{name} {n}.{ENDING}"));
    let mut names = std::iter::once(format!("{name}.{ENDING}")).chain(numbered).map(|name| folder.join(name));
    let target = names.find(|path| !path.exists()).unwrap_or_default();
    copy_to(conn, &target)?;
    Ok(target)
}

/// A file that is gone when it is no longer needed.
struct Temporary(PathBuf);

impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn copy_to(conn: &Connection, target: &Path) -> Result<(), String> {
    let error = |e: std::io::Error| e.to_string();
    let unique = format!(".openava-{}-{:?}", std::process::id(), std::thread::current().id());
    // SQLite writes beside the database. The target may be a stick or a network folder, where it could not
    // rely on locks; there the finished file is only copied.
    let folder = file_of(conn).map_or_else(std::env::temp_dir, |file| file.with_file_name(""));
    let made = Temporary(folder.join(format!("{unique}.tmp")));
    let _ = fs::remove_file(&made.0);
    let path = made.0.to_str().ok_or("the name of the folder is not valid Unicode")?;
    conn.execute("VACUUM INTO ?1", [path]).map_err(|e| e.to_string())?;

    let beside = Temporary(target.with_file_name(format!("{unique}.part")));
    fs::copy(&made.0, &beside.0).map_err(error)?;
    // A full disk or a pulled stick shows here at the latest.
    File::options().write(true).open(&beside.0).and_then(|file| file.sync_all()).map_err(error)?;
    fs::rename(&beside.0, target).map_err(error)
}

/// Replaces the content of a database in one step, also for other processes that have it open.
fn copy_all(from: &Connection, to: &mut Connection) -> Result<()> {
    let give_up = Instant::now() + PATIENCE;
    let backup = Backup::new(from, to)?;
    loop {
        match backup.step(-1)? {
            StepResult::Done => return Ok(()),
            _ if Instant::now() >= give_up => {
                let busy = rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY);
                return Err(rusqlite::Error::SqliteFailure(busy, None).into());
            }
            _ => std::thread::sleep(Duration::from_millis(10)),
        }
    }
}
