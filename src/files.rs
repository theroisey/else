//! Uploaded files (spec §7): content sniffing and content-addressed storage under
//! `DATA_DIR/files/<first 2 hex>/<sha256>`.

use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use rusqlite::{Transaction, params};

use crate::db::DbError;
use crate::db::migrate::sha256_hex;

/// At most 25 MB per file.
pub const MAX_FILE: usize = 26_214_400;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Png,
    Jpeg,
    Webp,
    Gif,
    Pdf,
    Docx,
    Xlsx,
    Pptx,
    Txt,
    Csv,
    Zip,
    Mp4,
    Mov,
    Webm,
    Svg,
}

impl Kind {
    pub fn mime(self) -> &'static str {
        match self {
            Kind::Png => "image/png",
            Kind::Jpeg => "image/jpeg",
            Kind::Webp => "image/webp",
            Kind::Gif => "image/gif",
            Kind::Pdf => "application/pdf",
            Kind::Docx => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            Kind::Xlsx => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            Kind::Pptx => {
                "application/vnd.openxmlformats-officedocument.presentationml.presentation"
            }
            Kind::Txt => "text/plain",
            Kind::Csv => "text/csv",
            Kind::Zip => "application/zip",
            Kind::Mp4 => "video/mp4",
            Kind::Mov => "video/quicktime",
            Kind::Webm => "video/webm",
            Kind::Svg => "image/svg+xml",
        }
    }

    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Kind::Png => &["png"],
            Kind::Jpeg => &["jpg", "jpeg"],
            Kind::Webp => &["webp"],
            Kind::Gif => &["gif"],
            Kind::Pdf => &["pdf"],
            Kind::Docx => &["docx"],
            Kind::Xlsx => &["xlsx"],
            Kind::Pptx => &["pptx"],
            Kind::Txt => &["txt"],
            Kind::Csv => &["csv"],
            Kind::Zip => &["zip"],
            Kind::Mp4 => &["mp4", "m4v"],
            Kind::Mov => &["mov"],
            Kind::Webm => &["webm"],
            Kind::Svg => &["svg"],
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum FileError {
    NotAllowed,
    Mismatch,
}

/// The file's kind from its bytes; the name's extension must agree.
pub fn sniff(name: &str, bytes: &[u8]) -> Result<Kind, FileError> {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    let binary = infer::get(bytes).map(|t| t.mime_type());
    let kind = match binary {
        Some("image/png") => Kind::Png,
        Some("image/jpeg") => Kind::Jpeg,
        Some("image/webp") => Kind::Webp,
        Some("image/gif") => Kind::Gif,
        Some("application/pdf") => Kind::Pdf,
        // Office files are zips; infer's guess depends on entry order, so read the part names.
        Some(m) if m == "application/zip" || m.starts_with("application/vnd.openxmlformats") => {
            ooxml_kind(bytes)
        }
        Some("video/mp4") | Some("video/x-m4v") => Kind::Mp4,
        Some("video/quicktime") => Kind::Mov,
        Some("video/webm") => Kind::Webm,
        // Text-like matches (XML, HTML, scripts) are judged as text below.
        Some(m) if m.starts_with("text/") || m == "application/xml" => text_kind(bytes, &ext)?,
        Some(_) => return Err(FileError::NotAllowed),
        None => text_kind(bytes, &ext)?,
    };
    if kind.extensions().contains(&ext.as_str()) {
        Ok(kind)
    } else {
        Err(FileError::Mismatch)
    }
}

/// DOCX, XLSX or PPTX by their main part name (zip entry names are stored uncompressed), else ZIP.
fn ooxml_kind(bytes: &[u8]) -> Kind {
    let has = |needle: &[u8]| bytes.windows(needle.len()).any(|w| w == needle);
    if !has(b"[Content_Types].xml") {
        Kind::Zip
    } else if has(b"word/document.xml") {
        Kind::Docx
    } else if has(b"xl/workbook.xml") {
        Kind::Xlsx
    } else if has(b"ppt/presentation.xml") {
        Kind::Pptx
    } else {
        Kind::Zip
    }
}

fn text_kind(bytes: &[u8], ext: &str) -> Result<Kind, FileError> {
    let utf16 = bytes.starts_with(b"\xff\xfe") || bytes.starts_with(b"\xfe\xff");
    let text = match std::str::from_utf8(bytes) {
        Ok(t) if !t.contains('\0') => t,
        // Legacy encodings (cp1254 from Turkish Excel) or UTF-16 with a BOM: plain text and
        // CSV only. They download as attachments under nosniff and a sandbox CSP.
        Ok(_) if !utf16 => return Err(FileError::NotAllowed),
        _ => {
            return match ext {
                "csv" => Ok(Kind::Csv),
                "txt" => Ok(Kind::Txt),
                _ => Err(FileError::NotAllowed),
            };
        }
    };
    let mut rest = text.trim_start_matches('\u{feff}').trim_start();
    // Skip an XML prolog, comments and a doctype before the root element.
    loop {
        if rest.starts_with("<?") || rest.starts_with("<!") {
            let end = if rest.starts_with("<!--") { "-->" } else { ">" };
            match rest.find(end) {
                Some(i) => rest = rest[i + end.len()..].trim_start(),
                None => break,
            }
        } else {
            break;
        }
    }
    Ok(if rest.starts_with("<svg") {
        Kind::Svg
    } else if ext == "csv" {
        Kind::Csv
    } else {
        Kind::Txt
    })
}

pub fn path_of(data_dir: &Path, sha: &str) -> PathBuf {
    data_dir.join("files").join(&sha[..2]).join(sha)
}

/// Stores `bytes` once by content and returns the sha256 hex.
pub fn store(data_dir: &Path, bytes: &[u8]) -> std::io::Result<String> {
    let sha = sha256_hex(bytes);
    let path = path_of(data_dir, &sha);
    if path.exists() {
        return Ok(sha);
    }
    let dir = path.parent().expect("files/<xx>");
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(".{sha}.{}", uuid::Uuid::new_v4()));
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, &path)?;
    Ok(sha)
}

/// Rewrites the blob if a purge removed it between `store` and the row insert.
pub fn ensure_stored(data_dir: &Path, sha: &str, bytes: &[u8]) -> std::io::Result<()> {
    if path_of(data_dir, sha).exists() {
        return Ok(());
    }
    store(data_dir, bytes).map(|_| ())
}

/// Deletes staged uploads older than `older_than` and their blobs when no row shares them.
pub fn purge_staged(
    tx: &Transaction,
    data_dir: &Path,
    older_than: DateTime<Utc>,
) -> Result<usize, DbError> {
    let cutoff = older_than.format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let stale: Vec<(String, String)> = {
        let mut st = tx.prepare(
            "SELECT id, sha256 FROM files
             WHERE staged_by IS NOT NULL AND request_item_id IS NULL AND created_at < ?1",
        )?;
        st.query_map([&cutoff], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    for (id, _) in &stale {
        tx.execute("DELETE FROM files WHERE id = ?1", [id])?;
    }
    for (_, sha) in &stale {
        let left: i64 = tx.query_row(
            "SELECT COUNT(*) FROM files WHERE sha256 = ?1",
            params![sha],
            |r| r.get(0),
        )?;
        if left == 0 {
            let _ = std::fs::remove_file(path_of(data_dir, sha));
        }
    }
    Ok(stale.len())
}
