mod support;

use support::*;

#[tokio::test]
async fn health_returns_ok() {
    let t = test_app();
    let (status, body, _) = req("GET", "/health").send(&t.router).await;
    assert_eq!(status, 200);
    assert_eq!(body, serde_json::Value::String("ok".into()));
}
