//! The SQLite database. All SQL of OpenAVA lives in this module.

mod backup;
mod boq;
mod catalog;
mod offer;
mod tender;

use std::path::Path;
use std::time::{Duration, Instant};

use rusqlite::functions::FunctionFlags;
use rusqlite::types::{Assign, FromSql, FromSqlError, FromSqlResult, ToSql, ValueRef};
use rusqlite::{Connection, ErrorCode, OptionalExtension, Transaction, TransactionBehavior};

use crate::din276::CostGroup;
use crate::error::{Entity, Error, Field, Problem, Result};
use crate::text::fold;

pub use backup::ENDING as BACKUP_ENDING;

/// Marks the file as ours: "OAVA".
const APPLICATION_ID: i32 = 0x4F41_5641;
const MIGRATIONS: &[&str] = &[
    include_str!("../../migrations/0001_initial.sql"),
    include_str!("../../migrations/0002_offers.sql"),
    include_str!("../../migrations/0003_item_kinds.sql"),
    include_str!("../../migrations/0004_tenders.sql"),
    include_str!("../../migrations/0005_surcharges.sql"),
];

/// How long to wait for another process before giving up.
const PATIENCE: Duration = Duration::from_secs(5);

/// An open database. Several processes may have the same file open.
#[derive(Debug)]
pub struct Store {
    conn: Connection,
}

impl Store {
    /// Opens the file, creating it with its folder or upgrading it if needed.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(folder) = path.parent() {
            // If this fails, opening the file reports it.
            let _ = std::fs::create_dir_all(folder);
        }
        Self::prepare(Connection::open(path)?, Some(path))
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?, None)
    }

    /// A number that changes when another connection has written to the file, for example the
    /// assistant's. Own changes leave it as it is.
    pub fn data_version(&self) -> Result<i64> {
        Ok(self.conn.pragma_query_value(None, "data_version", |row| row.get(0))?)
    }

    /// `YYYY-MM-DD`
    pub fn today(&self) -> Result<String> {
        today(&self.conn)
    }

    /// With a `file`, a copy of it is kept if it has to be upgraded.
    fn prepare(conn: Connection, file: Option<&Path>) -> Result<Self> {
        conn.busy_timeout(PATIENCE)?;
        // Look before touching anything: the file may belong to another application.
        // In a transaction, so that it is not seen half created by another process.
        check_owner(&*conn.unchecked_transaction()?)?;
        use_wal(&conn)?;
        conn.pragma_update(None, "foreign_keys", true)?;
        conn.create_scalar_function(
            "fold",
            1,
            FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC | FunctionFlags::SQLITE_DIRECTONLY,
            |ctx| Ok(fold(ctx.get_raw(0).as_str()?)),
        )?;
        if let Some(file) = file {
            backup::before_upgrade(&conn, file)?;
        }
        let mut store = Self { conn };
        store.migrate()?;
        Ok(store)
    }

    fn migrate(&mut self) -> Result<()> {
        // Within the write lock, because another process may be doing the same.
        self.write(|tx| {
            let version = check_owner(tx)?;
            for (done, sql) in MIGRATIONS.iter().enumerate().skip(version) {
                tx.execute_batch(sql)?;
                tx.pragma_update(None, "user_version", done as i64 + 1)?;
            }
            tx.pragma_update(None, "application_id", APPLICATION_ID)?;
            Ok(())
        })
    }

    /// Runs `work` as a whole or not at all.
    fn write<T>(&mut self, work: impl FnOnce(&Transaction<'_>) -> Result<T>) -> Result<T> {
        let tx = self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let result = work(&tx)?;
        tx.commit()?;
        Ok(result)
    }
}

/// Lets others read while one writes. The mode stays with the file. SQLite does not wait
/// by itself when two processes switch a new file at the same moment.
fn use_wal(conn: &Connection) -> Result<()> {
    let give_up = Instant::now() + PATIENCE;
    loop {
        match conn.pragma_update(None, "journal_mode", "WAL") {
            Err(e) if e.sqlite_error_code() == Some(ErrorCode::DatabaseBusy) && Instant::now() < give_up => {
                std::thread::sleep(Duration::from_millis(10));
            }
            result => return Ok(result?),
        }
    }
}

/// Returns the schema version, or an error if the file is not for this version of OpenAVA.
fn check_owner(conn: &Connection) -> Result<usize> {
    let pragma = |name: &str| conn.pragma_query_value(None, name, |row| row.get::<_, i64>(0));
    let not_a_database = |e: rusqlite::Error| match e.sqlite_error_code() {
        Some(ErrorCode::NotADatabase) => Error::NotOpenAva,
        _ => e.into(),
    };
    let application = pragma("application_id").map_err(not_a_database)?;
    let version = pragma("user_version")?;
    let tables: i64 = conn.query_row("SELECT count(*) FROM sqlite_schema", [], |row| row.get(0))?;

    let empty = tables == 0 && version == 0 && application == 0;
    if !empty && application != i64::from(APPLICATION_ID) {
        return Err(Error::NotOpenAva);
    }
    match usize::try_from(version) {
        Ok(version) if version <= MIGRATIONS.len() => Ok(version),
        _ => Err(Error::NewerSchema),
    }
}

fn today(conn: &Connection) -> Result<String> {
    Ok(conn.query_row("SELECT date('now', 'localtime')", [], |row| row.get(0))?)
}

/// SQLite turns 30 February into 2 March, so only an unchanged date is a real one.
fn real_date(conn: &Connection, field: Field, date: &str) -> Result<String> {
    let real: Option<String> = conn.query_row("SELECT date(?1)", [date], |row| row.get(0))?;
    real.filter(|real| real == date).ok_or(Error::Invalid(field, Problem::NotADate))
}

/// Turns "no row" into an error that says what is missing.
fn found<T>(result: rusqlite::Result<T>, entity: Entity) -> Result<T> {
    result.optional()?.ok_or(Error::NotFound(entity))
}

/// For updates and deletes that must hit exactly one row.
fn affected(rows: usize, entity: Entity) -> Result<()> {
    if rows == 0 { Err(Error::NotFound(entity)) } else { Ok(()) }
}

/// Replaces a violated UNIQUE constraint by a clearer error.
fn or_taken<T>(result: rusqlite::Result<T>, taken: impl FnOnce() -> Error) -> Result<T> {
    result.map_err(|e| match &e {
        rusqlite::Error::SqliteFailure(f, _) if f.extended_code.get() == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE => {
            taken()
        }
        _ => e.into(),
    })
}

impl ToSql for CostGroup {
    fn to_sql(&self, target: Assign<'_>) -> rusqlite::Result<()> {
        self.code().to_sql(target)
    }
}

impl FromSql for CostGroup {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let code = u16::column_result(value)?;
        Self::new(code).map_err(|_| FromSqlError::OutOfRange(code.into()))
    }
}
