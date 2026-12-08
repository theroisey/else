//! Login-code delivery. Email is sent only for login codes, never for anything else.

use std::fmt;
use std::future::Future;
use std::pin::Pin;

#[derive(Debug)]
pub struct MailError(pub String);

impl fmt::Display for MailError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "mail delivery failed: {}", self.0)
    }
}

impl std::error::Error for MailError {}

pub type MailFuture<'a> = Pin<Box<dyn Future<Output = Result<(), MailError>> + Send + 'a>>;

pub trait Mailer: Send + Sync {
    fn send_code<'a>(&'a self, to: &'a str, code: &'a str, locale: &'a str) -> MailFuture<'a>;
}

/// Development mailer (`ELSE_DEV=1` only): logs that a code was sent, never the code itself.
/// With `ELSE_TEST_CODE_FILE` set it writes the last code to that file for browser tests.
pub struct LogMailer {
    code_file: Option<std::path::PathBuf>,
}

impl LogMailer {
    pub fn new(code_file: Option<std::path::PathBuf>) -> Self {
        Self { code_file }
    }
}

impl Mailer for LogMailer {
    fn send_code<'a>(&'a self, _to: &'a str, code: &'a str, _locale: &'a str) -> MailFuture<'a> {
        tracing::info!("code sent");
        Box::pin(async move {
            if let Some(path) = &self.code_file {
                std::fs::write(path, code).map_err(|e| MailError(e.to_string()))?;
            }
            Ok(())
        })
    }
}

use lettre::message::{Mailbox, MultiPart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

use crate::config::{SmtpConfig, SmtpTls};

/// Sends login codes over SMTP.
pub struct SmtpMailer {
    from: Mailbox,
    transport: AsyncSmtpTransport<Tokio1Executor>,
}

impl SmtpMailer {
    pub fn new(cfg: &SmtpConfig) -> Result<Self, MailError> {
        let from: Mailbox = cfg
            .from
            .parse()
            .map_err(|_| MailError("SMTP_FROM is not a valid mailbox".into()))?;
        let tls = match cfg.tls {
            SmtpTls::None => Tls::None,
            SmtpTls::Starttls | SmtpTls::Tls => {
                let params = TlsParameters::builder(cfg.host.clone())
                    .build_rustls()
                    .map_err(|e| MailError(e.to_string()))?;
                if cfg.tls == SmtpTls::Tls {
                    Tls::Wrapper(params)
                } else {
                    Tls::Required(params)
                }
            }
        };
        let mut builder = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&cfg.host)
            .port(cfg.port)
            .tls(tls)
            .timeout(Some(std::time::Duration::from_secs(20)));
        if let (Some(u), Some(p)) = (&cfg.username, &cfg.password) {
            builder = builder.credentials(Credentials::new(u.clone(), p.clone()));
        }
        Ok(Self {
            from,
            transport: builder.build(),
        })
    }
}

/// (subject, title, instruction, warning) per locale.
fn template(locale: &str) -> (&'static str, &'static str, &'static str, &'static str) {
    match locale {
        "tr" => (
            "Roisey Else giriş kodunuz",
            "Girişinizi doğrulayın",
            "Roisey Else'e girmek için bu kodu kullanın. Kod 10 dakika geçerlidir.",
            "Kodu kimseyle paylaşmayın. Giriş isteğini siz yapmadıysanız bu e-postayı yok sayın.",
        ),
        "ro" => (
            "Codul de conectare Roisey Else",
            "Confirmați conectarea",
            "Folosiți acest cod pentru a accesa Roisey Else. Codul este valabil 10 minute.",
            "Nu divulgați codul nimănui. Dacă nu ați solicitat conectarea, ignorați acest mesaj.",
        ),
        "de" => (
            "Ihr Roisey Else Anmeldecode",
            "Anmeldung bestätigen",
            "Verwenden Sie diesen Code für Roisey Else. Er ist 10 Minuten gültig.",
            "Geben Sie den Code niemals weiter. Falls Sie keine Anmeldung angefordert haben, ignorieren Sie diese E-Mail.",
        ),
        "fr" => (
            "Votre code de connexion Roisey Else",
            "Confirmez votre connexion",
            "Utilisez ce code pour accéder à Roisey Else. Il est valable 10 minutes.",
            "Ne communiquez ce code à personne. Si vous n’êtes pas à l’origine de cette demande, ignorez cet e-mail.",
        ),
        _ => (
            "Your Roisey Else sign-in code",
            "Verify your sign-in",
            "Use this code to sign in to Roisey Else. It is valid for 10 minutes.",
            "Never share this code. If you did not request it, ignore this email.",
        ),
    }
}

fn message(from: &Mailbox, to: &str, code: &str, locale: &str) -> Result<Message, MailError> {
    if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return Err(MailError("invalid code".into()));
    }
    let (subject, title, instruction, warning) = template(locale);
    let text = format!("Roisey Else\n\n{title}\n\n{instruction}\n\n{code}\n\n{warning}\n");
    let html = format!(
        "<!doctype html><html><body style=\"margin:0;background:#f4f1ea;color:#1c2a22;font-family:Arial,sans-serif\">\
<table role=\"presentation\" style=\"width:100%;padding:24px\"><tr><td align=\"center\">\
<table role=\"presentation\" style=\"width:100%;max-width:480px;background:#fffdf8;padding:32px;border:1px solid #ddd6c8\"><tr><td>\
<p style=\"letter-spacing:3px;font-size:12px\">ROISEY ELSE</p>\
<h1 style=\"font-family:Georgia,serif;font-weight:400;font-size:26px\">{title}</h1>\
<p style=\"line-height:1.6\">{instruction}</p>\
<p style=\"font-size:34px;letter-spacing:8px\">{code}</p>\
<p style=\"font-size:13px;line-height:1.6\">{warning}</p>\
</td></tr></table></td></tr></table></body></html>"
    );
    Message::builder()
        .from(from.clone())
        .to(to
            .parse()
            .map_err(|_| MailError("invalid recipient".into()))?)
        .subject(subject)
        .multipart(MultiPart::alternative_plain_html(text, html))
        .map_err(|e| MailError(e.to_string()))
}

impl Mailer for SmtpMailer {
    fn send_code<'a>(&'a self, to: &'a str, code: &'a str, locale: &'a str) -> MailFuture<'a> {
        Box::pin(async move {
            let msg = message(&self.from, to, code, locale)?;
            self.transport
                .send(msg)
                .await
                .map(|_| ())
                .map_err(|e| MailError(e.to_string()))
        })
    }
}
