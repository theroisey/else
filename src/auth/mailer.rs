//! Login-code delivery. Email is sent only for login codes, never for anything else.

use std::fmt;
use std::future::Future;
use std::pin::Pin;

use super::otp::Delivery;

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
    fn send_code<'a>(&'a self, d: &'a Delivery) -> MailFuture<'a>;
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
    fn send_code<'a>(&'a self, d: &'a Delivery) -> MailFuture<'a> {
        tracing::info!("code sent");
        Box::pin(async move {
            if let Some(path) = &self.code_file {
                std::fs::write(path, &d.code).map_err(|e| MailError(e.to_string()))?;
            }
            Ok(())
        })
    }
}

use lettre::message::Mailbox;
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};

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

impl Mailer for SmtpMailer {
    fn send_code<'a>(&'a self, d: &'a Delivery) -> MailFuture<'a> {
        Box::pin(async move {
            let msg = super::mail_template::message(&self.from, d)?;
            self.transport
                .send(msg)
                .await
                .map(|_| ())
                .map_err(|e| MailError(e.to_string()))
        })
    }
}
