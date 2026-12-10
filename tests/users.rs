mod support;

use roisey_else::auth::Role;
use serde_json::{Value, json};
use support::*;

async fn invite(t: &TestApp, cookie: &str, csrf: &str, body: Value) -> (u16, Value) {
    let mut body = body;
    body["request_id"] = json!(rid());
    let (s, b, _) = req("POST", "/api/users")
        .auth(cookie, csrf)
        .json(body)
        .send(&t.router)
        .await;
    (s.as_u16(), b)
}

#[tokio::test]
async fn admin_invites_partner_and_client() {
    let t = test_app();
    insert_client(&t.state, "c1", "Acme").await;
    let (cookie, csrf, _) = login_as(&t.state, Role::Admin, None).await;

    let (s, p) = invite(
        &t,
        &cookie,
        &csrf,
        json!({"name": "Pelin", "email": "Pelin@X.test", "role": "partner"}),
    )
    .await;
    assert_eq!(s, 200, "{p}");
    assert_eq!(p["status"], "invited");
    assert_eq!(p["email"], "pelin@x.test");

    let (s, c) = invite(
        &t,
        &cookie,
        &csrf,
        json!({"name": "Can", "email": "can@x.test", "role": "client", "client_id": "c1"}),
    )
    .await;
    assert_eq!(s, 200, "{c}");
    assert_eq!(c["client_id"], "c1");

    let (s, list, _) = req("GET", "/api/users")
        .cookie(&cookie)
        .send(&t.router)
        .await;
    assert_eq!(s, 200);
    let roles: Vec<&str> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|u| u["role"].as_str().unwrap())
        .collect();
    assert_eq!(roles, vec!["admin", "partner", "client"]);
    assert_eq!(list[2]["client_name"], "Acme");
}

#[tokio::test]
async fn non_admin_cannot_list_or_invite() {
    let t = test_app();
    insert_client(&t.state, "c1", "Acme").await;
    for (role, client) in [(Role::Partner, None), (Role::Client, Some("c1"))] {
        let (cookie, csrf, _) = login_as(&t.state, role, client).await;
        let (s, b, _) = req("GET", "/api/users")
            .cookie(&cookie)
            .send(&t.router)
            .await;
        assert_eq!((s.as_u16(), b), (403, json!({"error": "forbidden"})));
        let (s, b) = invite(
            &t,
            &cookie,
            &csrf,
            json!({"name": "X", "email": "x@x.test", "role": "partner"}),
        )
        .await;
        assert_eq!((s, b), (403, json!({"error": "forbidden"})));
    }
}

#[tokio::test]
async fn email_unique_case_insensitive() {
    let t = test_app();
    let (cookie, csrf, _) = login_as(&t.state, Role::Admin, None).await;
    assert_eq!(
        invite(
            &t,
            &cookie,
            &csrf,
            json!({"name": "A", "email": "a@x.com", "role": "partner"})
        )
        .await
        .0,
        200
    );
    let (s, b) = invite(
        &t,
        &cookie,
        &csrf,
        json!({"name": "A2", "email": "A@x.com", "role": "partner"}),
    )
    .await;
    assert_eq!((s, b), (409, json!({"error": "email_taken"})));
}

#[tokio::test]
async fn client_role_requires_client_id() {
    let t = test_app();
    let (cookie, csrf, _) = login_as(&t.state, Role::Admin, None).await;
    let (s, b) = invite(
        &t,
        &cookie,
        &csrf,
        json!({"name": "C", "email": "c@x.test", "role": "client"}),
    )
    .await;
    assert_eq!((s, b), (422, json!({"error": "client_required"})));
    let (s, b) = invite(
        &t,
        &cookie,
        &csrf,
        json!({"name": "C", "email": "c@x.test", "role": "client", "client_id": "missing"}),
    )
    .await;
    assert_eq!((s, b), (422, json!({"error": "client_required"})));
}

#[tokio::test]
async fn partner_cannot_have_client_id() {
    let t = test_app();
    insert_client(&t.state, "c1", "Acme").await;
    let (cookie, csrf, _) = login_as(&t.state, Role::Admin, None).await;
    let (s, b) = invite(
        &t,
        &cookie,
        &csrf,
        json!({"name": "P", "email": "p@x.test", "role": "partner", "client_id": "c1"}),
    )
    .await;
    assert_eq!((s, b), (422, json!({"error": "client_not_allowed"})));
}

#[tokio::test]
async fn invalid_invite_fields_are_rejected() {
    let t = test_app();
    let (cookie, csrf, _) = login_as(&t.state, Role::Admin, None).await;
    let (s, b) = invite(
        &t,
        &cookie,
        &csrf,
        json!({"name": " ", "email": "p@x.test", "role": "partner"}),
    )
    .await;
    assert_eq!((s, b), (422, json!({"error": "name_required"})));
    let (s, b) = invite(
        &t,
        &cookie,
        &csrf,
        json!({"name": "P", "email": "nope", "role": "partner"}),
    )
    .await;
    assert_eq!((s, b), (422, json!({"error": "email_invalid"})));
    let (s, b) = invite(
        &t,
        &cookie,
        &csrf,
        json!({"name": "P", "email": "p@x.test", "role": "owner"}),
    )
    .await;
    assert_eq!((s, b), (422, json!({"error": "invalid_body"})));
}

#[tokio::test]
async fn disabled_user_session_is_rejected() {
    let t = test_app();
    let (admin, admin_csrf, _) = login_as(&t.state, Role::Admin, None).await;
    let (user, _, user_id) = login_as(&t.state, Role::Partner, None).await;
    assert_eq!(
        req("GET", "/api/me").cookie(&user).send(&t.router).await.0,
        200
    );

    let (s, b, _) = req("PATCH", &format!("/api/users/{user_id}"))
        .auth(&admin, &admin_csrf)
        .json(json!({"request_id": rid(), "status": "disabled"}))
        .send(&t.router)
        .await;
    assert_eq!(s, 200, "{b}");
    assert_eq!(b["status"], "disabled");

    assert_eq!(
        req("GET", "/api/me").cookie(&user).send(&t.router).await.0,
        401
    );
    assert_eq!(scalar(&t.state, "SELECT COUNT(*) FROM sessions WHERE user_id IN (SELECT id FROM users WHERE status = 'disabled')").await, 0);
    assert_eq!(
        scalar(
            &t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'user.disabled'"
        )
        .await,
        1
    );
}

#[tokio::test]
async fn cannot_disable_self() {
    let t = test_app();
    let (cookie, csrf, id) = login_as(&t.state, Role::Admin, None).await;
    let (s, b, _) = req("PATCH", &format!("/api/users/{id}"))
        .auth(&cookie, &csrf)
        .json(json!({"request_id": rid(), "status": "disabled"}))
        .send(&t.router)
        .await;
    assert_eq!(
        (s.as_u16(), b),
        (422, json!({"error": "cannot_disable_self"}))
    );
}

#[tokio::test]
async fn me_returns_profile_and_updates_preferences() {
    let t = test_app();
    insert_client(&t.state, "c1", "Acme").await;
    let (cookie, csrf, id) = login_as(&t.state, Role::Client, Some("c1")).await;
    let (s, me, _) = req("GET", "/api/me").cookie(&cookie).send(&t.router).await;
    assert_eq!(s, 200);
    assert_eq!(me["id"], id);
    assert_eq!(me["role"], "client");
    assert_eq!(me["client_name"], "Acme");
    assert_eq!(me["csrf"], csrf);
    assert_eq!(me["view_as"], Value::Null);
    assert_eq!(
        me["today"],
        today(&t.state).to_string(),
        "today in APP_TIMEZONE"
    );
    assert_eq!(
        me["timezone"], "Europe/Istanbul",
        "reminder times are shown in it"
    );

    let (s, me, _) = req("PATCH", "/api/me")
        .auth(&cookie, &csrf)
        .json(json!({"locale": "de", "theme": "dark"}))
        .send(&t.router)
        .await;
    assert_eq!(s, 200);
    assert_eq!(
        (me["locale"].as_str(), me["theme"].as_str()),
        (Some("de"), Some("dark"))
    );

    let (s, b, _) = req("PATCH", "/api/me")
        .auth(&cookie, &csrf)
        .json(json!({"locale": "xx"}))
        .send(&t.router)
        .await;
    assert_eq!((s.as_u16(), b), (422, json!({"error": "invalid_body"})));
}

#[tokio::test]
async fn view_as_reads_as_target_and_blocks_writes() {
    let t = test_app();
    let (cookie, csrf, _) = login_as(&t.state, Role::Admin, None).await;
    let (_, _, partner_id) = login_as(&t.state, Role::Partner, None).await;
    let (_, _, other_admin) = login_as(&t.state, Role::Admin, None).await;

    let (s, b, _) = req("POST", "/api/view-as")
        .auth(&cookie, &csrf)
        .json(json!({"user_id": other_admin}))
        .send(&t.router)
        .await;
    assert_eq!(
        (s.as_u16(), b),
        (422, json!({"error": "cannot_view_admin"}))
    );

    let (s, _, _) = req("POST", "/api/view-as")
        .auth(&cookie, &csrf)
        .json(json!({"user_id": partner_id}))
        .send(&t.router)
        .await;
    assert_eq!(s, 200);

    // The viewer keeps their own language while viewing someone in another one.
    exec(
        &t.state,
        "UPDATE users SET locale = CASE WHEN role = 'partner' THEN 'de' ELSE 'en' END",
    )
    .await;
    let (_, me, _) = req("GET", "/api/me").cookie(&cookie).send(&t.router).await;
    assert_eq!(me["locale"], "en");
    assert!(me["view_as"].get("locale").is_none());
    assert_eq!(me["view_as"]["id"], partner_id);
    assert_eq!(me["view_as"]["role"], "partner");
    assert_eq!(me["role"], "admin");

    let (s, b, _) = req("PATCH", "/api/me")
        .auth(&cookie, &csrf)
        .json(json!({"theme": "dark"}))
        .send(&t.router)
        .await;
    assert_eq!((s.as_u16(), b), (403, json!({"error": "read_only"})));
    let (s, _, _) = req("GET", "/api/users")
        .cookie(&cookie)
        .send(&t.router)
        .await;
    assert_eq!(s, 403, "admin-only reads use the viewed identity");

    let (s, _, _) = req("DELETE", "/api/view-as")
        .auth(&cookie, &csrf)
        .send(&t.router)
        .await;
    assert_eq!(s, 200);
    let (s, _, _) = req("PATCH", "/api/me")
        .auth(&cookie, &csrf)
        .json(json!({"theme": "dark"}))
        .send(&t.router)
        .await;
    assert_eq!(s, 200);
    assert_eq!(
        scalar(
            &t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'view_as.started'"
        )
        .await,
        1
    );
}

#[tokio::test]
async fn writes_leave_audit_rows() {
    let t = test_app();
    let (cookie, csrf, admin_id) = login_as(&t.state, Role::Admin, None).await;
    let (s, u) = invite(
        &t,
        &cookie,
        &csrf,
        json!({"name": "Pelin", "email": "pelin@x.test", "role": "partner"}),
    )
    .await;
    assert_eq!(s, 200);
    let rows: Vec<String> = t
        .state
        .db
        .read(|c| {
            let mut st = c.prepare(
                "SELECT actor_id || '|' || action || '|' || entity || '|' || entity_id FROM audit",
            )?;
            let v = st
                .query_map([], |r| r.get(0))?
                .collect::<rusqlite::Result<Vec<String>>>()?;
            Ok::<_, roisey_else::db::DbError>(v)
        })
        .await
        .unwrap();
    assert_eq!(
        rows,
        vec![format!(
            "{admin_id}|user.invited|user|{}",
            u["id"].as_str().unwrap()
        )]
    );
    assert!(!rows[0].contains("pelin"));
}

#[tokio::test]
async fn reenabling_never_logged_in_invitee_restores_invited() {
    let t = test_app();
    let (cookie, csrf, _) = login_as(&t.state, Role::Admin, None).await;
    let (_, u) = invite(
        &t,
        &cookie,
        &csrf,
        json!({"name": "P", "email": "p@x.test", "role": "partner"}),
    )
    .await;
    let id = u["id"].as_str().unwrap().to_owned();
    for (status, want) in [("disabled", "disabled"), ("active", "invited")] {
        let (s, b, _) = req("PATCH", &format!("/api/users/{id}"))
            .auth(&cookie, &csrf)
            .json(json!({"request_id": rid(), "status": status}))
            .send(&t.router)
            .await;
        assert_eq!(s, 200, "{b}");
        assert_eq!(b["status"], want);
    }
    // A user who already logged in comes back as active.
    let (_, _, active_id) = login_as(&t.state, Role::Partner, None).await;
    for (status, want) in [("disabled", "disabled"), ("active", "active")] {
        let (_, b, _) = req("PATCH", &format!("/api/users/{active_id}"))
            .auth(&cookie, &csrf)
            .json(json!({"request_id": rid(), "status": status}))
            .send(&t.router)
            .await;
        assert_eq!(b["status"], want);
    }
}

#[tokio::test]
async fn patch_without_request_id_stores_no_idempotency_row() {
    let t = test_app();
    let (cookie, csrf, _) = login_as(&t.state, Role::Admin, None).await;
    let (_, _, pid) = login_as(&t.state, Role::Partner, None).await;
    for _ in 0..3 {
        let (s, _, _) = req("PATCH", &format!("/api/users/{pid}"))
            .auth(&cookie, &csrf)
            .json(json!({"name": "Renamed"}))
            .send(&t.router)
            .await;
        assert_eq!(s, 200);
    }
    assert_eq!(
        scalar(&t.state, "SELECT COUNT(*) FROM idempotency").await,
        0
    );
}

#[tokio::test]
async fn me_updates_name() {
    let t = test_app();
    let (cookie, csrf, _) = login_as(&t.state, Role::Partner, None).await;
    exec(&t.state, "DELETE FROM audit").await;
    let (s, me, _) = req("PATCH", "/api/me")
        .auth(&cookie, &csrf)
        .json(json!({"name": "  Ayşe Kaya "}))
        .send(&t.router)
        .await;
    assert_eq!(s, 200, "{me}");
    assert_eq!(me["name"], "Ayşe Kaya");
    for bad in ["", "   "] {
        let (s, b, _) = req("PATCH", "/api/me")
            .auth(&cookie, &csrf)
            .json(json!({"name": bad}))
            .send(&t.router)
            .await;
        assert_eq!((s.as_u16(), b), (422, json!({"error": "name_required"})));
    }
    assert_eq!(
        scalar(
            &t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'me.updated'"
        )
        .await,
        1
    );
}

#[tokio::test]
async fn names_are_validated_alike_on_every_path() {
    let t = test_app();
    let (cookie, csrf, _) = login_as(&t.state, Role::Admin, None).await;
    let other = insert_user(&t.state, "o@x.test", Role::Partner, None, "active").await;
    let long = "x".repeat(101);
    for (bad, code) in [
        (long.as_str(), "name_too_long"),
        ("Ay\u{7}şe", "name_invalid"),
        ("Ayşe\nKaya", "name_invalid"),
        ("  ", "name_required"),
    ] {
        let (s, b, _) = req("PATCH", "/api/me")
            .auth(&cookie, &csrf)
            .json(json!({"name": bad}))
            .send(&t.router)
            .await;
        assert_eq!((s.as_u16(), b), (422, json!({"error": code})), "me {bad:?}");
        let (s, b, _) = req("PATCH", &format!("/api/users/{other}"))
            .auth(&cookie, &csrf)
            .json(json!({"name": bad}))
            .send(&t.router)
            .await;
        assert_eq!(
            (s.as_u16(), b),
            (422, json!({"error": code})),
            "users {bad:?}"
        );
        let (s, b, _) = req("POST", "/api/users")
            .auth(&cookie, &csrf)
            .json(json!({"request_id": rid(), "name": bad, "email": "n@x.test", "role": "partner"}))
            .send(&t.router)
            .await;
        assert_eq!(
            (s.as_u16(), b),
            (422, json!({"error": code})),
            "invite {bad:?}"
        );
    }
    let ok = "x".repeat(100);
    let (s, _, _) = req("PATCH", "/api/me")
        .auth(&cookie, &csrf)
        .json(json!({"name": ok}))
        .send(&t.router)
        .await;
    assert_eq!(s, 200);
}

#[tokio::test]
async fn admin_sets_email_of_invited_user() {
    let t = test_app();
    let (cookie, csrf, _) = login_as(&t.state, Role::Admin, None).await;
    let (_, p) = invite(
        &t,
        &cookie,
        &csrf,
        json!({"name": "Tuna", "email": "partner-x@placeholder.invalid", "role": "partner"}),
    )
    .await;
    let id = p["id"].as_str().unwrap().to_owned();
    let (s, b, _) = req("PATCH", &format!("/api/users/{id}"))
        .auth(&cookie, &csrf)
        .json(json!({"request_id": rid(), "email": " Tuna@Real.Test "}))
        .send(&t.router)
        .await;
    assert_eq!(s, 200, "{b}");
    assert_eq!(b["email"], "tuna@real.test");
    assert_eq!(
        scalar(
            &t.state,
            "SELECT COUNT(*) FROM audit WHERE action = 'user.email'"
        )
        .await,
        1
    );
    let (s, _, _) = req("POST", "/api/auth/code")
        .header("origin", ORIGIN)
        .json(json!({"email": "tuna@real.test"}))
        .send(&t.router)
        .await;
    assert_eq!(s, 200);
    let sent = t.mailer.wait_for(1).await;
    assert_eq!(sent[0].0, "tuna@real.test");

    for (email, status, code) in [
        ("not-an-email", 422, "email_invalid"),
        ("tuna@real.test", 200, ""),
    ] {
        let (s, b, _) = req("PATCH", &format!("/api/users/{id}"))
            .auth(&cookie, &csrf)
            .json(json!({"request_id": rid(), "email": email}))
            .send(&t.router)
            .await;
        assert_eq!(s.as_u16(), status, "{email}: {b}");
        if !code.is_empty() {
            assert_eq!(b, json!({"error": code}));
        }
    }
}

#[tokio::test]
async fn email_taken_and_locked_after_activation() {
    let t = test_app();
    let (cookie, csrf, admin_id) = login_as(&t.state, Role::Admin, None).await;
    let (_, a) = invite(
        &t,
        &cookie,
        &csrf,
        json!({"name": "A", "email": "a@x.test", "role": "partner"}),
    )
    .await;
    let (_, b) = invite(
        &t,
        &cookie,
        &csrf,
        json!({"name": "B", "email": "b@x.test", "role": "partner"}),
    )
    .await;
    let patch = |id: String, email: &'static str| {
        let (cookie, csrf) = (cookie.clone(), csrf.clone());
        let router = t.router.clone();
        async move {
            let (s, b, _) = req("PATCH", &format!("/api/users/{id}"))
                .auth(&cookie, &csrf)
                .json(json!({"request_id": rid(), "email": email}))
                .send(&router)
                .await;
            (s.as_u16(), b)
        }
    };
    assert_eq!(
        patch(b["id"].as_str().unwrap().into(), "A@x.test").await,
        (409, json!({"error": "email_taken"}))
    );
    let _ = a;
    assert_eq!(
        patch(admin_id, "new@x.test").await,
        (422, json!({"error": "email_locked"}))
    );
}

#[tokio::test]
async fn email_change_voids_pending_codes() {
    let t = test_app();
    let (cookie, csrf, _) = login_as(&t.state, Role::Admin, None).await;
    let (_, p) = invite(
        &t,
        &cookie,
        &csrf,
        json!({"name": "Tuna", "email": "typo@x.test", "role": "partner"}),
    )
    .await;
    let id = p["id"].as_str().unwrap().to_owned();
    let (s, _, _) = req("POST", "/api/auth/code")
        .header("origin", ORIGIN)
        .json(json!({"email": "typo@x.test"}))
        .send(&t.router)
        .await;
    assert_eq!(s, 200);
    let code = t.mailer.wait_for(1).await[0].1.clone();
    let (s, b, _) = req("PATCH", &format!("/api/users/{id}"))
        .auth(&cookie, &csrf)
        .json(json!({"request_id": rid(), "email": "tuna@real.test", "status": "disabled"}))
        .send(&t.router)
        .await;
    assert_eq!(s, 200, "{b}");
    // Both changes are audited.
    assert_eq!(
        scalar(
            &t.state,
            "SELECT COUNT(*) FROM audit WHERE action IN ('user.email', 'user.disabled')"
        )
        .await,
        2
    );
    // Re-enable: the person is invited again, but the old code stays void.
    let (s, _, _) = req("PATCH", &format!("/api/users/{id}"))
        .auth(&cookie, &csrf)
        .json(json!({"request_id": rid(), "status": "active"}))
        .send(&t.router)
        .await;
    assert_eq!(s, 200);
    for email in ["typo@x.test", "tuna@real.test"] {
        let (s, _, _) = req("POST", "/api/auth/verify")
            .header("origin", ORIGIN)
            .json(json!({"email": email, "code": code}))
            .send(&t.router)
            .await;
        assert_ne!(s, 200, "old code must not sign in via {email}");
    }
}
