//! File upload, download and per-client lists (spec §7).

use axum::extract::{DefaultBodyLimit, Multipart, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::{OptionalExtension, named_params, params};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::app::AppState;
use crate::audit;
use crate::auth::{Actor, Writer};
use crate::db::DbError;
use crate::domain::visibility::{clients_where, files_where, scope};
use crate::error::ApiError;
use crate::files::{FileError, MAX_FILE, ensure_stored, path_of, sniff, store};
use crate::idempotency;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/files",
            post(upload)
                .get(list)
                .layer(DefaultBodyLimit::max(MAX_FILE + 64 * 1024)),
        )
        .route("/api/files/{id}", get(download))
}

fn multipart_err(e: axum::extract::multipart::MultipartError) -> ApiError {
    if e.status() == axum::http::StatusCode::PAYLOAD_TOO_LARGE {
        ApiError::TooLarge("file_too_large")
    } else {
        ApiError::Invalid("invalid_body")
    }
}

/// The last path segment, trimmed, at most 200 characters.
fn clean_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or("").trim();
    base.chars().filter(|c| !c.is_control()).take(200).collect()
}

async fn upload(
    State(state): State<AppState>,
    w: Writer,
    mut mp: Multipart,
) -> Result<Json<Value>, ApiError> {
    let actor = w.actor().clone();
    let (mut rid, mut client_id, mut file) = (None, None, None);
    while let Some(field) = mp.next_field().await.map_err(multipart_err)? {
        match field.name() {
            Some("request_id") => rid = Some(field.text().await.map_err(multipart_err)?),
            Some("client_id") => client_id = Some(field.text().await.map_err(multipart_err)?),
            Some("file") => {
                let name = clean_name(field.file_name().unwrap_or(""));
                let bytes = field.bytes().await.map_err(multipart_err)?;
                if bytes.len() > MAX_FILE {
                    return Err(ApiError::TooLarge("file_too_large"));
                }
                file = Some((name, bytes));
            }
            _ => {}
        }
    }
    let rid: Uuid = rid
        .and_then(|r| r.trim().parse().ok())
        .ok_or(ApiError::Invalid("invalid_body"))?;
    let client_id = client_id
        .map(|c| c.trim().to_owned())
        .filter(|c| !c.is_empty())
        .ok_or(ApiError::Invalid("client_required"))?;
    let (name, bytes) = file
        .filter(|(n, _)| !n.is_empty())
        .ok_or(ApiError::Invalid("file_required"))?;
    let kind = sniff(&name, &bytes).map_err(|e| match e {
        FileError::NotAllowed => ApiError::Invalid("file_type_not_allowed"),
        FileError::Mismatch => ApiError::Invalid("file_type_mismatch"),
    })?;

    let sc = scope(&actor);
    let cid = client_id.clone();
    let archived: Option<Option<String>> = state
        .db
        .read(move |c| {
            c.query_row(
                &format!(
                    "SELECT c.archived_at FROM clients c WHERE c.id = :id AND {}",
                    clients_where(&sc)
                ),
                named_params! {":id": cid, ":scope": sc.param()},
                |r| r.get(0),
            )
            .optional()
            .map_err(DbError::from)
        })
        .await?;
    match archived {
        None => return Err(ApiError::NotFound),
        Some(Some(_)) => return Err(ApiError::Invalid("client_archived")),
        Some(None) => {}
    }

    let dir = state.config.data_dir.clone();
    let size = bytes.len() as i64;
    let bytes = std::sync::Arc::new(bytes);
    let kept = bytes.clone();
    let sha = tokio::task::spawn_blocking(move || store(&dir, &bytes))
        .await
        .map_err(|_| ApiError::Internal)?
        .map_err(|e| {
            tracing::error!(error = %e, "file store failed");
            ApiError::Internal
        })?;
    let dir = state.config.data_dir.clone();
    let sha_kept = sha.clone();
    let out = state
        .db
        .write(move |tx| {
            idempotency::run(tx, &actor, rid, |tx| {
                // The purge job holds the writer while it deletes blobs; inside this transaction
                // no purge can run, so re-check that the blob still exists.
                ensure_stored(&dir, &sha, &kept).map_err(|e| {
                    tracing::error!(error = %e, "file store failed");
                    ApiError::Internal
                })?;
                let id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO files(id, sha256, name, mime, size, client_id, uploaded_by, staged_by)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
                    params![id, sha, name, kind.mime(), size, client_id, actor.user_id],
                )
                .map_err(DbError::from)?;
                audit::record(tx, &actor, "file.uploaded", "file", &id)?;
                Ok(json!({"id": id, "name": name, "mime": kind.mime(), "size": size}))
            })
        })
        .await;
    // A replay, a conflict or a failed write keeps no row: drop the blob unless a row uses it.
    // This runs as a write, so no upload can sit between its own check and its insert.
    let dir = state.config.data_dir.clone();
    let _ = state
        .db
        .write(move |tx| {
            let used: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM files WHERE sha256 = ?1)",
                [&sha_kept],
                |r| r.get(0),
            )?;
            if !used {
                let _ = std::fs::remove_file(path_of(&dir, &sha_kept));
            }
            Ok::<_, DbError>(())
        })
        .await;
    Ok(Json(out?))
}

/// RFC 5987 percent-encoding for `filename*`.
fn pct(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

async fn download(
    State(state): State<AppState>,
    actor: Actor,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let sc = scope(&actor);
    let me = actor.effective().user_id;
    let row: Option<(String, String, String)> = state
        .db
        .read(move |c| {
            c.query_row(
                &format!(
                    "SELECT f.sha256, f.name, f.mime FROM files f
                     WHERE f.id = :id AND {}
                       AND (f.request_item_id IS NOT NULL OR f.staged_by = :me)",
                    files_where(&sc)
                ),
                named_params! {":id": id, ":scope": sc.param(), ":me": me},
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(DbError::from)
        })
        .await?;
    let (sha, name, mime) = row.ok_or(ApiError::NotFound)?;
    let file = tokio::fs::File::open(path_of(&state.config.data_dir, &sha))
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "file blob missing");
            ApiError::Internal
        })?;
    let len = file.metadata().await.map_err(|_| ApiError::Internal)?.len();
    // Stream the file: up to 25 MB never sits in memory.
    let body = axum::body::Body::from_stream(tokio_util::io::ReaderStream::new(file));
    let ascii: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_graphic() && c != '"' && c != '\\' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let disposition = format!(
        "attachment; filename=\"{ascii}\"; filename*=UTF-8''{}",
        pct(&name)
    );
    let mut h = HeaderMap::new();
    let v = |s: &str| HeaderValue::from_str(s).map_err(|_| ApiError::Internal);
    h.insert(header::CONTENT_TYPE, v(&mime)?);
    h.insert(header::CONTENT_DISPOSITION, v(&disposition)?);
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; sandbox"),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    h.insert(header::CONTENT_LENGTH, HeaderValue::from(len));
    Ok((h, body).into_response())
}

#[derive(Deserialize)]
struct ListQuery {
    client_id: Option<String>,
}

async fn list(
    State(state): State<AppState>,
    actor: Actor,
    Query(q): Query<ListQuery>,
) -> Result<Json<Value>, ApiError> {
    let sc = scope(&actor);
    let client = q.client_id.unwrap_or_default();
    let rows = state
        .db
        .read(move |c| {
            let mut st = c.prepare(&format!(
                "SELECT f.id, f.name, f.mime, f.size, r.id, r.number, u.name, f.created_at
                 FROM files f
                 JOIN request_items i ON i.id = f.request_item_id
                 JOIN requests r ON r.id = i.request_id
                 LEFT JOIN users u ON u.id = f.uploaded_by
                 WHERE (:client = '' OR f.client_id = :client) AND {}
                 ORDER BY f.created_at DESC, f.rowid DESC",
                files_where(&sc)
            ))?;
            let rows = st
                .query_map(
                    named_params! {":client": client, ":scope": sc.param()},
                    |r| {
                        Ok(json!({
                            "id": r.get::<_, String>(0)?,
                            "name": r.get::<_, String>(1)?,
                            "mime": r.get::<_, String>(2)?,
                            "size": r.get::<_, i64>(3)?,
                            "request_id": r.get::<_, String>(4)?,
                            "request_number": r.get::<_, i64>(5)?,
                            "uploaded_by_name": r.get::<_, Option<String>>(6)?,
                            "created_at": r.get::<_, String>(7)?,
                        }))
                    },
                )?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok::<_, DbError>(rows)
        })
        .await?;
    Ok(Json(Value::Array(rows)))
}
