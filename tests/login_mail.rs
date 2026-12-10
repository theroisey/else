//! The login-code email: letter design, locales, escaping and MIME layout.

use roisey_else::auth::mail_template::{message_bytes, render};
use roisey_else::auth::otp::{CODE_TTL_SECS, Delivery};

const LOCALES: [&str; 5] = ["tr", "en", "ro", "de", "fr"];

fn delivery(name: &str, locale: &str) -> Delivery {
    Delivery {
        to: "a@x.test".into(),
        name: name.into(),
        code: "482913".into(),
        locale: locale.into(),
    }
}

#[test]
fn every_locale_renders_the_letter() {
    for locale in LOCALES {
        let m = render(locale, "Ada Yılmaz", "482913");
        assert!(
            m.html.contains(&format!("<html lang=\"{locale}\"")),
            "{locale}: lang"
        );
        assert!(m.html.contains("482913"), "{locale}: code in html");
        assert!(m.text.contains("482913"), "{locale}: code in text");
        assert!(m.html.contains("Ada Yılmaz"), "{locale}: name");
        assert!(m.html.contains("ROISEY"), "{locale}: brand");
        assert!(
            !m.html.contains("ROİSEY") && !m.html.contains("Roİsey"),
            "{locale}: dotted I"
        );
        assert!(
            !m.html.contains("text-transform"),
            "{locale}: caps are literal"
        );
        assert!(
            m.html.contains("cid:crest") && m.html.contains("cid:guilloche"),
            "{locale}: inline images"
        );
        assert!(
            !m.html.contains("http://") && !m.html.contains("https://"),
            "{locale}: no remote content"
        );
        assert!(!m.html.contains("<script"), "{locale}: no script");
        assert!(!m.subject.is_empty(), "{locale}: subject");
    }
}

#[test]
fn subjects_and_texts_follow_the_locale() {
    assert_eq!(
        render("tr", "A", "482913").subject,
        "Roisey Else giriş kodunuz"
    );
    assert_eq!(
        render("en", "A", "482913").subject,
        "Your Roisey Else sign-in code"
    );
    assert!(render("tr", "Ada", "482913").html.contains("Sayın Ada,"));
    assert!(render("en", "Ada", "482913").html.contains("Dear Ada,"));
    assert!(
        render("de", "Ada", "482913")
            .html
            .contains("Mit freundlichen Grüßen")
    );
    assert!(render("fr", "Ada", "482913").html.contains("Bonjour Ada,"));
    assert!(render("ro", "Ada", "482913").html.contains("Cu stimă,"));
    assert!(
        render("tr", "Ada", "482913")
            .html
            .contains("On dakika süreyle geçerlidir.")
    );
    // Unknown locales fall back to English.
    assert_eq!(
        render("xx", "A", "482913").subject,
        "Your Roisey Else sign-in code"
    );
}

#[test]
fn validity_text_matches_the_code_lifetime() {
    // The letter says "ten minutes" in words; keep it in step with the real lifetime.
    assert_eq!(CODE_TTL_SECS, 600);
}

#[test]
fn name_is_escaped() {
    let m = render("en", "<b>Eve</b> & \"Co\"", "482913");
    assert!(
        m.html
            .contains("&lt;b&gt;Eve&lt;/b&gt; &amp; &quot;Co&quot;")
    );
    assert!(!m.html.contains("<b>Eve"));
}

#[test]
fn missing_name_uses_a_neutral_greeting() {
    let tr = render("tr", "  ", "482913");
    assert!(!tr.html.contains("Sayın ,") && tr.html.contains("İyi günler,"));
    let en = render("en", "", "482913");
    assert!(!en.html.contains("Dear ,") && en.html.contains("Good day,"));
}

#[test]
fn message_is_alternative_text_and_related_html_with_inline_images() {
    let raw = String::from_utf8(
        message_bytes("Roisey Else <noreply@x.test>", &delivery("Ada", "tr")).unwrap(),
    )
    .unwrap();
    assert!(raw.contains("multipart/alternative"));
    assert!(raw.contains("multipart/related"));
    assert!(raw.contains("text/plain"));
    assert!(raw.contains("text/html"));
    assert_eq!(
        raw.matches("Content-Type: image/png").count(),
        2,
        "{raw:.400}"
    );
    assert!(raw.contains("Content-ID: <crest>"));
    assert!(raw.contains("Content-ID: <guilloche>"));
    assert!(raw.contains("Content-Disposition: inline"));
}

#[test]
fn message_rejects_a_bad_code_or_recipient() {
    let mut d = delivery("Ada", "tr");
    d.code = "12ab56".into();
    assert!(message_bytes("Roisey Else <noreply@x.test>", &d).is_err());
    let mut d = delivery("Ada", "tr");
    d.to = "not an address".into();
    assert!(message_bytes("Roisey Else <noreply@x.test>", &d).is_err());
}

#[test]
fn statements_name_roisey_else_not_roisey_alone() {
    // "Roisey" alone is allowed only as the wordmark, image alt and signature.
    for locale in LOCALES {
        let m = render(locale, "Ada", "482913");
        for (part, body) in [("html", &m.html), ("text", &m.text)] {
            for (i, _) in body.match_indices("Roisey") {
                let rest = &body[i + "Roisey".len()..];
                assert!(
                    rest.starts_with(" Else")
                        || rest.starts_with('<')
                        || rest.starts_with('\n')
                        || rest.starts_with('"'),
                    "{locale} {part}: bare Roisey before {:?}",
                    &rest[..rest.len().min(30)]
                );
            }
        }
        assert!(
            m.html.matches("Roisey Else").count() >= 2,
            "{locale}: warning and footer"
        );
    }
}
