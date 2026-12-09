mod support;

use roisey_else::auth::Role;
use roisey_else::db::DbError;
use roisey_else::files::{Kind, purge_staged, sniff};
use serde_json::Value;
use support::*;

const PNG: &[u8] =
    b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\xc4\x89";
const ELF: &[u8] = b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0\x02\0\x3e\0";

/// A stored (uncompressed) zip with the given entries; CRCs are left zero.
fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, data) in entries {
        out.extend_from_slice(b"PK\x03\x04\x14\0\0\0\0\0\0\0\0\0\0\0\0\0");
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);
    }
    out
}

fn blobs(t: &TestApp) -> usize {
    let mut n = 0;
    if let Ok(dirs) = std::fs::read_dir(t.dir.path().join("files")) {
        for d in dirs.flatten() {
            n += std::fs::read_dir(d.path()).map(|e| e.count()).unwrap_or(0);
        }
    }
    n
}

async fn setup() -> (TestApp, String, String) {
    let t = test_app();
    insert_client(&t.state, "A", "Alfa").await;
    insert_client(&t.state, "B", "Beta").await;
    let (c, s, _) = login_as(&t.state, Role::Admin, None).await;
    (t, c, s)
}

#[test]
fn sniff_reads_content_not_names() {
    assert_eq!(sniff("a.png", PNG).unwrap(), Kind::Png);
    assert_eq!(
        sniff("a.PDF", b"%PDF-1.4\n%\xe2\xe3\n1 0 obj").unwrap(),
        Kind::Pdf
    );
    let docx = zip(&[
        ("[Content_Types].xml", b"<Types/>"),
        ("word/document.xml", b"<w:document/>"),
    ]);
    assert_eq!(sniff("brief.docx", &docx).unwrap(), Kind::Docx);
    let xlsx = zip(&[
        ("[Content_Types].xml", b"<Types/>"),
        ("_rels/.rels", b"<Relationships/>"),
        ("xl/workbook.xml", b"<workbook/>"),
    ]);
    assert_eq!(sniff("t.xlsx", &xlsx).unwrap(), Kind::Xlsx);
    assert_eq!(sniff("a.zip", &zip(&[("x.txt", b"x")])).unwrap(), Kind::Zip);
    let m4v = b"\0\0\0\x18ftypM4V \0\0\0\x01M4V isom\0\0\0\x08free";
    assert_eq!(sniff("klip.m4v", m4v).unwrap(), Kind::Mp4);
    assert!(
        sniff("a.docx", &zip(&[("x.txt", b"x")])).is_err(),
        "a plain zip is not a docx"
    );
    assert_eq!(sniff("a.csv", b"a,b\n1,2\n").unwrap(), Kind::Csv);
    assert_eq!(
        sniff("a.txt", "Merhaba dünya".as_bytes()).unwrap(),
        Kind::Txt
    );
    assert_eq!(
        sniff(
            "x.svg",
            b"<?xml version=\"1.0\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\"/>"
        )
        .unwrap(),
        Kind::Svg
    );
    // Excel on Turkish Windows saves CSV in cp1254; Notepad may save UTF-16 with a BOM.
    assert_eq!(
        sniff("liste.csv", b"Ad;\xdeehir\nAy\xfee;\xddzmir\n").unwrap(),
        Kind::Csv
    );
    assert_eq!(sniff("not.txt", b"\xff\xfeM\0e\0r\0").unwrap(), Kind::Txt);
    assert!(
        sniff("a.svg", b"<svg \xfe/>").is_err(),
        "only csv and txt may be non-UTF-8"
    );
    assert!(sniff("a.pdf", PNG).is_err());
    assert!(sniff("a.txt", b"bin\0ary").is_err());
}

#[tokio::test]
async fn upload_then_download_with_safe_headers() {
    let (t, c, s) = setup().await;
    let (st, f) = upload(&t, &c, &s, "A", "not ları.txt", b"hello").await;
    assert_eq!(st, 200, "{f}");
    assert_eq!(
        (f["mime"].clone(), f["size"].clone()),
        (Value::from("text/plain"), Value::from(5))
    );
    let (st, body, res) = req("GET", &format!("/api/files/{}", f["id"].as_str().unwrap()))
        .cookie(&c)
        .send_bytes(&t.router)
        .await;
    assert_eq!(st, 200);
    assert_eq!(body, b"hello");
    let h = |k: &str| res.headers()[k].to_str().unwrap().to_owned();
    assert!(h("content-disposition").starts_with("attachment;"));
    assert!(h("content-disposition").contains("filename*=UTF-8''not%20lar%C4%B1.txt"));
    assert_eq!(h("x-content-type-options"), "nosniff");
    assert_eq!(h("content-security-policy"), "default-src 'none'; sandbox");
    assert_eq!(
        scalar(
            &t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'file.uploaded'"
        )
        .await,
        1
    );
}

#[tokio::test]
async fn sniffing_rejects_lies_and_svg_downloads_as_attachment() {
    let (t, c, s) = setup().await;
    assert_eq!(
        upload(&t, &c, &s, "A", "invoice.pdf", PNG).await,
        (422, serde_json::json!({"error": "file_type_mismatch"}))
    );
    assert_eq!(
        upload(&t, &c, &s, "A", "notes.txt", ELF).await,
        (422, serde_json::json!({"error": "file_type_not_allowed"}))
    );
    let (st, f) = upload(
        &t,
        &c,
        &s,
        "A",
        "x.svg",
        b"<svg><script>alert(1)</script></svg>",
    )
    .await;
    assert_eq!(st, 200, "{f}");
    let (_, _, res) = req("GET", &format!("/api/files/{}", f["id"].as_str().unwrap()))
        .cookie(&c)
        .send_bytes(&t.router)
        .await;
    assert!(
        res.headers()["content-disposition"]
            .to_str()
            .unwrap()
            .starts_with("attachment")
    );
    assert_eq!(
        res.headers()["content-security-policy"],
        "default-src 'none'; sandbox"
    );
}

#[tokio::test]
async fn file_of_other_firm_is_404() {
    let (t, c, s) = setup().await;
    let (_, f) = upload(&t, &c, &s, "A", "a.png", PNG).await;
    let id = f["id"].as_str().unwrap().to_owned();
    // Attach it so it is no longer only the uploader's.
    exec(&t.state, "INSERT INTO requests(id, number, client_id, target, title, type) VALUES ('r1', 1000, 'A', 'dev', 't', 'bug')").await;
    exec(
        &t.state,
        "INSERT INTO request_items(id, request_id, kind, body) VALUES ('i1', 'r1', 'message', 'x')",
    )
    .await;
    exec(
        &t.state,
        "UPDATE files SET request_item_id = 'i1', staged_by = NULL",
    )
    .await;
    let (own, _, _) = login_as(&t.state, Role::Client, Some("A")).await;
    let (cb, _, _) = login_as(&t.state, Role::Client, Some("B")).await;
    let (p, _, _) = login_as(&t.state, Role::Partner, None).await;
    let get = |cookie: String| {
        let path = format!("/api/files/{id}");
        let router = t.router.clone();
        async move {
            req("GET", &path)
                .cookie(&cookie)
                .send_bytes(&router)
                .await
                .0
                .as_u16()
        }
    };
    assert_eq!(get(own.clone()).await, 200);
    for cookie in [cb.clone(), p.clone()] {
        assert_eq!(get(cookie.clone()).await, 404);
        let (_, list, _) = req("GET", "/api/files?client_id=A")
            .cookie(&cookie)
            .send(&t.router)
            .await;
        assert_eq!(list, serde_json::json!([]));
    }
    let (_, list, _) = req("GET", "/api/files?client_id=A")
        .cookie(&own)
        .send(&t.router)
        .await;
    assert_eq!(list[0]["request_number"], 1000);
    // A client may not upload for another firm.
    let (cc, cs, _) = login_as(&t.state, Role::Client, Some("B")).await;
    assert_eq!(upload(&t, &cc, &cs, "A", "a.png", PNG).await.0, 404);
}

#[tokio::test]
async fn staged_file_is_only_the_uploaders() {
    let (t, c, s) = setup().await;
    let (_, f) = upload(&t, &c, &s, "A", "a.png", PNG).await;
    let (other, _, _) = login_as(&t.state, Role::Admin, None).await;
    let (st, _, _) = req("GET", &format!("/api/files/{}", f["id"].as_str().unwrap()))
        .cookie(&other)
        .send_bytes(&t.router)
        .await;
    assert_eq!(st, 404);
}

#[tokio::test]
async fn oversize_upload_is_413() {
    let (t, c, s) = setup().await;
    let big = vec![b'a'; 26_214_401];
    assert_eq!(
        upload(&t, &c, &s, "A", "big.txt", &big).await,
        (413, serde_json::json!({"error": "file_too_large"}))
    );
    assert_eq!(blobs(&t), 0);
}

#[tokio::test]
async fn same_content_is_stored_once() {
    let (t, c, s) = setup().await;
    upload(&t, &c, &s, "A", "a.png", PNG).await;
    upload(&t, &c, &s, "B", "b.png", PNG).await;
    assert_eq!(blobs(&t), 1);
    assert_eq!(scalar(&t.state, "SELECT COUNT(*) FROM files").await, 2);
}

#[tokio::test]
async fn stale_staged_files_are_purged() {
    let (t, c, s) = setup().await;
    upload(&t, &c, &s, "A", "a.png", PNG).await;
    upload(&t, &c, &s, "A", "kept.png", PNG).await;
    upload(&t, &c, &s, "A", "alone.txt", b"only me").await;
    exec(&t.state, "INSERT INTO requests(id, number, client_id, target, title, type) VALUES ('r1', 1000, 'A', 'dev', 't', 'bug')").await;
    exec(
        &t.state,
        "INSERT INTO request_items(id, request_id, kind, body) VALUES ('i1', 'r1', 'message', 'x')",
    )
    .await;
    exec(
        &t.state,
        "UPDATE files SET request_item_id = 'i1', staged_by = NULL WHERE name = 'kept.png'",
    )
    .await;
    exec(
        &t.state,
        "UPDATE files SET created_at = '2020-01-01T00:00:00Z'",
    )
    .await;
    assert_eq!(blobs(&t), 2);
    let dir = t.dir.path().to_owned();
    let n = t
        .state
        .db
        .write(move |tx| purge_staged(tx, &dir, chrono::Utc::now() - chrono::Duration::hours(24)))
        .await
        .unwrap();
    assert_eq!(n, 2);
    assert_eq!(scalar(&t.state, "SELECT COUNT(*) FROM files").await, 1);
    assert_eq!(
        blobs(&t),
        1,
        "the shared PNG blob stays, the lone text blob goes"
    );
    let _ = DbError::Task(String::new());
}

#[test]
fn ensure_stored_rewrites_a_blob_removed_by_a_purge() {
    let dir = tempfile::tempdir().unwrap();
    let sha = roisey_else::files::store(dir.path(), PNG).unwrap();
    let path = roisey_else::files::path_of(dir.path(), &sha);
    std::fs::remove_file(&path).unwrap();
    roisey_else::files::ensure_stored(dir.path(), &sha, PNG).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), PNG);
}

#[tokio::test]
async fn replayed_upload_leaves_no_orphan_blob() {
    let (t, c, s) = setup().await;
    let id = rid();
    for bytes in [b"first".as_slice(), b"second".as_slice()] {
        let (ct, body) = multipart(
            &[("request_id", &id), ("client_id", "A")],
            Some(("a.txt", bytes)),
        );
        let (st, _, _) = req("POST", "/api/files")
            .auth(&c, &s)
            .raw(&ct, body)
            .send(&t.router)
            .await;
        assert_eq!(st, 200);
    }
    assert_eq!(scalar(&t.state, "SELECT COUNT(*) FROM files").await, 1);
    assert_eq!(blobs(&t), 1, "the replay's bytes are not kept");
}
