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

/// Development mailer: logs that a code was sent, never the code itself.
pub struct LogMailer;

impl Mailer for LogMailer {
    fn send_code<'a>(&'a self, _to: &'a str, _code: &'a str, _locale: &'a str) -> MailFuture<'a> {
        tracing::info!("code sent");
        Box::pin(async { Ok(()) })
    }
}
