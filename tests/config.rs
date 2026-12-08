use std::collections::HashMap;

use roisey_else::config::{Config, SmtpTls};

fn cfg(pairs: &[(&str, &str)]) -> Result<Config, String> {
    let map: HashMap<String, String> = pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    Config::from_lookup(|k| map.get(k).cloned()).map_err(|e| e.to_string())
}

#[test]
fn defaults_apply_with_only_public_origin() {
    let c = cfg(&[("PUBLIC_ORIGIN", "https://else.example.com")]).unwrap();
    assert_eq!(c.http_address.to_string(), "0.0.0.0:8080");
    assert_eq!(c.data_dir.to_str(), Some("/data"));
    assert_eq!(c.web_dir.to_str(), Some("/app/web"));
    assert!(c.cookie_secure);
    assert_eq!(c.timezone, chrono_tz::Europe::Istanbul);
    assert!(c.smtp.is_none());
}

#[test]
fn public_origin_is_required() {
    assert!(cfg(&[]).unwrap_err().contains("PUBLIC_ORIGIN"));
}

#[test]
fn public_origin_must_be_bare_http_origin() {
    for bad in [
        "else.example.com",
        "ftp://x.test",
        "https://x.test/app",
        "https://x.test/",
        "https://",
    ] {
        let err = cfg(&[("PUBLIC_ORIGIN", bad)]).unwrap_err();
        assert!(err.contains("PUBLIC_ORIGIN"), "{bad}: {err}");
    }
    assert!(cfg(&[("PUBLIC_ORIGIN", "http://127.0.0.1:8080")]).is_ok());
}

#[test]
fn cookie_secure_and_timezone_parse() {
    let c = cfg(&[
        ("PUBLIC_ORIGIN", "http://localhost:8080"),
        ("COOKIE_SECURE", "false"),
        ("APP_TIMEZONE", "Europe/Bucharest"),
    ])
    .unwrap();
    assert!(!c.cookie_secure);
    assert_eq!(c.timezone, chrono_tz::Europe::Bucharest);
    assert!(
        cfg(&[
            ("PUBLIC_ORIGIN", "http://a.test"),
            ("COOKIE_SECURE", "maybe")
        ])
        .is_err()
    );
    assert!(
        cfg(&[
            ("PUBLIC_ORIGIN", "http://a.test"),
            ("APP_TIMEZONE", "Mars/Base")
        ])
        .is_err()
    );
}

#[test]
fn smtp_requires_from_when_host_is_set() {
    let err = cfg(&[
        ("PUBLIC_ORIGIN", "http://a.test"),
        ("SMTP_HOST", "mail.test"),
    ])
    .unwrap_err();
    assert!(err.contains("SMTP_FROM"), "{err}");
    let c = cfg(&[
        ("PUBLIC_ORIGIN", "http://a.test"),
        ("SMTP_HOST", "mail.test"),
        ("SMTP_FROM", "Else <no-reply@a.test>"),
        ("SMTP_SECURITY", "tls"),
        ("SMTP_PORT", "465"),
    ])
    .unwrap();
    let smtp = c.smtp.unwrap();
    assert_eq!(smtp.host, "mail.test");
    assert_eq!(smtp.port, 465);
    assert_eq!(smtp.tls, SmtpTls::Tls);
    assert!(smtp.username.is_none());
}

#[test]
fn public_origin_is_normalized_to_what_browsers_send() {
    for (given, want) in [
        ("https://Else.Example.COM", "https://else.example.com"),
        ("HTTPS://else.example.com:443", "https://else.example.com"),
        ("http://localhost:80", "http://localhost"),
        ("http://127.0.0.1:8080", "http://127.0.0.1:8080"),
    ] {
        assert_eq!(
            cfg(&[("PUBLIC_ORIGIN", given)]).unwrap().public_origin,
            want,
            "{given}"
        );
    }
}
