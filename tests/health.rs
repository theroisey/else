mod support;

use support::*;

#[tokio::test]
async fn health_returns_ok() {
    let t = test_app();
    let (status, body, _) = req("GET", "/health").send(&t.router).await;
    assert_eq!(status, 200);
    assert_eq!(body, serde_json::Value::String("ok".into()));
}

#[tokio::test]
async fn static_pages_carry_strict_security_headers() {
    let t = test_app();
    std::fs::write(
        t.dir.path().join("index.html"),
        "<!doctype html><title>x</title>",
    )
    .unwrap();
    for path in ["/", "/clients", "/api/me"] {
        let (_, _, res) = req("GET", path).send(&t.router).await;
        let h = res.headers();
        assert_eq!(
            h.get("content-security-policy")
                .and_then(|v| v.to_str().ok()),
            Some(
                "default-src 'self'; img-src 'self' data:; style-src 'self'; script-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'"
            ),
            "{path}"
        );
        assert_eq!(
            h.get("x-content-type-options").unwrap(),
            "nosniff",
            "{path}"
        );
        assert_eq!(h.get("referrer-policy").unwrap(), "same-origin", "{path}");
    }
    let (status, body, _) = req("GET", "/clients").send(&t.router).await;
    assert_eq!(status, 200);
    assert!(
        body.as_str().unwrap().contains("<title>x</title>"),
        "SPA fallback serves index.html"
    );
}

#[tokio::test]
async fn dev_log_mailer_writes_code_file_only_when_configured() {
    use roisey_else::auth::mailer::{LogMailer, Mailer};
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("code.txt");
    let d = |code: &str| roisey_else::auth::otp::Delivery {
        to: "a@x.test".into(),
        name: "A".into(),
        code: code.into(),
        locale: "tr".into(),
    };
    LogMailer::new(Some(file.clone()))
        .send_code(&d("123456"))
        .await
        .unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "123456");
    LogMailer::new(None).send_code(&d("654321")).await.unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "123456");
}

#[tokio::test]
async fn unknown_api_path_is_json_404() {
    let t = test_app();
    std::fs::write(t.dir.path().join("index.html"), "<!doctype html>").unwrap();
    for method in ["GET", "POST"] {
        let (status, body, _) = req(method, "/api/does-not-exist").send(&t.router).await;
        assert_eq!(status, 404, "{method}");
        assert_eq!(body, serde_json::json!({"error": "not_found"}), "{method}");
    }
}
