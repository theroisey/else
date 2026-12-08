//! Manual consistent backup: online SQLite copy + files tree + SHA256SUMS.

use std::fmt;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::backup::Backup;
use rusqlite::{Connection, OpenFlags};
use sha2::{Digest, Sha256};

#[derive(Debug)]
pub enum BackupError {
    DestinationExists(PathBuf),
    Io(io::Error),
    Sqlite(rusqlite::Error),
}

impl fmt::Display for BackupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BackupError::DestinationExists(p) => {
                write!(f, "destination_exists: {}", p.display())
            }
            BackupError::Io(e) => write!(f, "io: {e}"),
            BackupError::Sqlite(e) => write!(f, "sqlite: {e}"),
        }
    }
}

impl std::error::Error for BackupError {}

impl From<io::Error> for BackupError {
    fn from(e: io::Error) -> Self {
        BackupError::Io(e)
    }
}

impl From<rusqlite::Error> for BackupError {
    fn from(e: rusqlite::Error) -> Self {
        BackupError::Sqlite(e)
    }
}

/// Backs up into `dest/else-<UTC yyyymmddTHHMMSS>/`. Returns that directory.
pub fn run(data_dir: &Path, dest: &Path) -> Result<PathBuf, BackupError> {
    let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%S").to_string();
    run_at(data_dir, dest, &stamp)
}

/// Same as [`run`] with an explicit timestamp label.
pub fn run_at(data_dir: &Path, dest: &Path, stamp: &str) -> Result<PathBuf, BackupError> {
    let out = dest.join(format!("else-{stamp}"));
    fs::create_dir_all(dest)?;
    match fs::create_dir(&out) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            return Err(BackupError::DestinationExists(out));
        }
        Err(e) => return Err(e.into()),
    }

    let src = Connection::open_with_flags(
        data_dir.join("else.db"),
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    src.busy_timeout(Duration::from_secs(5))?;
    let mut dst = Connection::open(out.join("else.db"))?;
    {
        let backup = Backup::new(&src, &mut dst)?;
        backup.run_to_completion(1000, Duration::from_millis(10), None)?;
    }
    drop(dst);

    let mut copied = vec!["else.db".to_owned()];
    let files = data_dir.join("files");
    if files.is_dir() {
        copy_tree(&files, &out.join("files"), "files", &mut copied)?;
    }
    copied.sort();
    let mut sums = String::new();
    for rel in &copied {
        sums.push_str(&format!("{}  {rel}\n", sha256_file(&out.join(rel))?));
    }
    fs::write(out.join("SHA256SUMS"), sums)?;
    Ok(out)
}

/// Copies regular files and directories; symlinks and special files are skipped.
fn copy_tree(from: &Path, to: &Path, rel: &str, out: &mut Vec<String>) -> io::Result<()> {
    fs::create_dir_all(to)?;
    let mut entries: Vec<_> = fs::read_dir(from)?.collect::<io::Result<_>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        let kind = entry.file_type()?;
        let child_rel = format!("{rel}/{name_str}");
        if kind.is_dir() {
            copy_tree(&entry.path(), &to.join(&name), &child_rel, out)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), to.join(&name))?;
            out.push(child_rel);
        }
    }
    Ok(())
}

fn sha256_file(path: &Path) -> io::Result<String> {
    let mut f = fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}
