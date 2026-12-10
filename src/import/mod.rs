//! `else import`: copies the legacy SQLite into an empty Else database (spec §12).
//!
//! The source is opened read-only and immutable. Everything is written in one
//! transaction; the §12.3 checks run inside it, before commit. A failed check still
//! commits (the report is the record) but makes the command exit 1; any `Err` rolls
//! back and removes the files already written. Legacy ids are kept as new ids.

mod money;
mod people;
pub(crate) mod position;
mod reconcile;
mod report;
mod requests;
mod work;

use std::fmt;
use std::path::{Path, PathBuf};

use chrono_tz::Tz;
use rusqlite::{Connection, OpenFlags, Transaction, TransactionBehavior};

use crate::db::{DbError, configure, migrate};
pub use report::{Report, money};

/// Tables that must hold no row before an import. `audit` catches an earlier import.
const MUST_BE_EMPTY: [&str; 7] = [
    "users", "clients", "charges", "requests", "tasks", "expenses", "audit",
];

#[derive(Debug)]
pub enum ImportError {
    SourceHasWal,
    SourceOpen(String),
    TargetNotEmpty,
    /// The legacy data breaks a rule the import relies on; nothing was written.
    Invariant(String),
    Db(DbError),
    Io(std::io::Error),
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImportError::SourceHasWal => write!(
                f,
                "source_has_wal: the legacy database has a non-empty -wal file; make a clean copy with `sqlite3 old.db \".backup clean.db\"`"
            ),
            ImportError::SourceOpen(e) => write!(f, "source_open: {e}"),
            ImportError::TargetNotEmpty => write!(
                f,
                "target_not_empty: import only into a fresh data directory"
            ),
            ImportError::Invariant(e) => write!(f, "invariant: {e}"),
            ImportError::Db(e) => write!(f, "{e}"),
            ImportError::Io(e) => write!(f, "io: {e}"),
        }
    }
}

impl std::error::Error for ImportError {}

impl From<DbError> for ImportError {
    fn from(e: DbError) -> Self {
        ImportError::Db(e)
    }
}

impl From<rusqlite::Error> for ImportError {
    fn from(e: rusqlite::Error) -> Self {
        ImportError::Db(DbError::Sqlite(e))
    }
}

impl From<std::io::Error> for ImportError {
    fn from(e: std::io::Error) -> Self {
        ImportError::Io(e)
    }
}

impl From<crate::domain::money::MoneyError> for ImportError {
    fn from(e: crate::domain::money::MoneyError) -> Self {
        ImportError::Invariant(format!("money: {e:?}"))
    }
}

/// What the command prints: counts and the report path, never names or amounts.
#[derive(Debug)]
pub struct Summary {
    pub report_path: PathBuf,
    pub differences: usize,
    pub counts: Vec<(&'static str, usize)>,
}

#[allow(dead_code)] // TEMP: read by the mappers of Tasks 3–7
pub(crate) struct Ctx<'a> {
    pub src: &'a Connection,
    pub tx: &'a Transaction<'a>,
    pub data_dir: &'a Path,
    pub tz: Tz,
    /// Import time, `%Y-%m-%dT%H:%M:%SZ`.
    pub now: String,
    pub report: Report,
    pub counts: Vec<(&'static str, usize)>,
    /// Files stored under `<data>/files`, removed again if the import fails.
    pub written: Vec<PathBuf>,
}

/// A legacy instant (`…:07.123456Z`) as an Else instant (`…:07Z`).
pub fn instant(s: &str) -> String {
    match s.find('.') {
        Some(i) => format!("{}Z", &s[..i]),
        None => s.to_owned(),
    }
}

/// A legacy instant with milliseconds kept (`…:07.123Z`), for thread order.
pub fn instant_ms(s: &str) -> String {
    match s.find('.') {
        Some(i) => format!("{}Z", &s[..(i + 4).min(s.len() - 1)]),
        None => s.trim_end_matches('Z').to_owned() + ".000Z",
    }
}

fn open_source(from: &Path) -> Result<Connection, ImportError> {
    let mut wal = from.as_os_str().to_owned();
    wal.push("-wal");
    if std::fs::metadata(PathBuf::from(wal)).is_ok_and(|m| m.len() > 0) {
        return Err(ImportError::SourceHasWal);
    }
    if !from.is_file() {
        return Err(ImportError::SourceOpen(format!(
            "{} is not a file",
            from.display()
        )));
    }
    let uri = format!("file:{}?mode=ro&immutable=1", from.display());
    let src = Connection::open_with_flags(
        uri,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    )
    .map_err(|e| ImportError::SourceOpen(e.to_string()))?;
    src.query_row("SELECT count(*) FROM collections", [], |r| {
        r.get::<_, i64>(0)
    })
    .map_err(|e| ImportError::SourceOpen(format!("not a legacy Else database: {e}")))?;
    Ok(src)
}

fn open_target(data_dir: &Path) -> Result<Connection, ImportError> {
    std::fs::create_dir_all(data_dir)?;
    let mut conn = Connection::open(data_dir.join("else.db"))?;
    configure(&conn)?;
    migrate::run(&mut conn)?;
    for table in MUST_BE_EMPTY {
        let n: i64 = conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))?;
        if n > 0 {
            return Err(ImportError::TargetNotEmpty);
        }
    }
    Ok(conn)
}

/// Runs the import. `Ok` means committed; check `Summary::differences` for the verdict.
pub fn run(from: &Path, data_dir: &Path, tz: Tz) -> Result<Summary, ImportError> {
    let src = open_source(from)?;
    let mut conn = open_target(data_dir)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut ctx = Ctx {
        src: &src,
        tx: &tx,
        data_dir,
        tz,
        now: chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
        report: Report::default(),
        counts: Vec::new(),
        written: Vec::new(),
    };
    let result = steps(&mut ctx);
    let Ctx {
        report,
        counts,
        written,
        ..
    } = ctx;
    let committed = result.and_then(|()| tx.commit().map_err(ImportError::from));
    if let Err(e) = committed {
        for path in &written {
            let _ = std::fs::remove_file(path);
        }
        return Err(e);
    }
    let report_path = data_dir.join("import-report.md");
    let name = from
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    std::fs::write(&report_path, report.markdown(&name))?;
    Ok(Summary {
        report_path,
        differences: report.differences(),
        counts,
    })
}

fn steps(ctx: &mut Ctx) -> Result<(), ImportError> {
    people::import_people(ctx)?;
    money::import_money(ctx)?;
    money::import_expenses(ctx)?;
    requests::import_requests(ctx)?;
    work::import_work(ctx)?;
    reconcile::run(ctx)?;
    ctx.tx.execute(
        "INSERT INTO audit(actor_id, action, entity, entity_id) VALUES (NULL, 'import', 'import', NULL)",
        [],
    )?;
    ctx.report.write_log(ctx.tx)?;
    Ok(())
}
