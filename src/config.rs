//! Runtime configuration from environment variables.

use std::fmt;
use std::net::SocketAddr;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Config {
    pub http_address: SocketAddr,
    pub data_dir: PathBuf,
    pub web_dir: PathBuf,
    /// Exact browser origin, e.g. `https://else.example.com` (no path, no trailing slash).
    pub public_origin: String,
    pub cookie_secure: bool,
    pub timezone: chrono_tz::Tz,
    pub smtp: Option<SmtpConfig>,
    /// `ELSE_DEV=1`: allows running without SMTP (codes are not delivered, only logged as sent).
    pub dev: bool,
    /// `TRUST_PROXY=true`: take the client IP from the last `X-Forwarded-For` entry.
    pub trust_proxy: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmtpTls {
    Starttls,
    Tls,
    None,
}

#[derive(Clone)]
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    pub from: String,
    pub tls: SmtpTls,
}

impl fmt::Debug for SmtpConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SmtpConfig")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("username", &self.username)
            .field("password", &self.password.as_ref().map(|_| "<redacted>"))
            .field("from", &self.from)
            .field("tls", &self.tls)
            .finish()
    }
}

#[derive(Debug)]
pub struct ConfigError(pub String);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid configuration: {}", self.0)
    }
}

impl std::error::Error for ConfigError {}

fn bad(key: &str, why: &str) -> ConfigError {
    ConfigError(format!("{key}: {why}"))
}

fn flag(v: Option<&str>, key: &str) -> Result<bool, ConfigError> {
    match v {
        None | Some("false") | Some("0") => Ok(false),
        Some("true") | Some("1") => Ok(true),
        Some(_) => Err(bad(key, "must be true or false")),
    }
}

/// Lowercases scheme and host and drops the default port, matching the
/// `Origin` header browsers send.
fn normalize_origin(s: &str) -> String {
    let lower = s.to_ascii_lowercase();
    for (scheme, port) in [("https://", ":443"), ("http://", ":80")] {
        if let Some(host) = lower.strip_prefix(scheme) {
            return format!("{scheme}{}", host.strip_suffix(port).unwrap_or(host));
        }
    }
    lower
}

fn valid_origin(s: &str) -> bool {
    let rest = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"));
    match rest {
        Some(host) => {
            !host.is_empty()
                && !host.contains(['/', '?', '#', '@', ' '])
                && !host.starts_with(':')
                && !host.ends_with(':')
        }
        None => false,
    }
}

impl Config {
    pub fn from_env() -> Result<Config, ConfigError> {
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    /// Builds the config from any key lookup; empty values count as unset.
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Config, ConfigError> {
        let get = |k: &str| {
            get(k)
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };

        let http_address = get("HTTP_ADDRESS")
            .unwrap_or_else(|| "0.0.0.0:8080".into())
            .parse()
            .map_err(|_| bad("HTTP_ADDRESS", "must be host:port"))?;

        let public_origin =
            get("PUBLIC_ORIGIN").ok_or_else(|| bad("PUBLIC_ORIGIN", "is required"))?;
        let public_origin = normalize_origin(&public_origin);
        if !valid_origin(&public_origin) {
            return Err(bad(
                "PUBLIC_ORIGIN",
                "must be an http(s) origin without path",
            ));
        }

        let cookie_secure = match get("COOKIE_SECURE").as_deref() {
            None | Some("true") | Some("1") => true,
            Some("false") | Some("0") => false,
            Some(_) => return Err(bad("COOKIE_SECURE", "must be true or false")),
        };

        let timezone = get("APP_TIMEZONE")
            .unwrap_or_else(|| "Europe/Istanbul".into())
            .parse()
            .map_err(|_| bad("APP_TIMEZONE", "unknown IANA time zone"))?;

        let smtp = match get("SMTP_HOST") {
            None => None,
            Some(host) => {
                let tls = match get("SMTP_SECURITY").as_deref() {
                    None | Some("starttls") => SmtpTls::Starttls,
                    Some("tls") => SmtpTls::Tls,
                    Some("none") => SmtpTls::None,
                    Some(_) => return Err(bad("SMTP_SECURITY", "must be starttls, tls or none")),
                };
                let default_port = match tls {
                    SmtpTls::Tls => "465",
                    SmtpTls::Starttls => "587",
                    SmtpTls::None => "25",
                };
                let port = get("SMTP_PORT")
                    .unwrap_or_else(|| default_port.into())
                    .parse()
                    .map_err(|_| bad("SMTP_PORT", "must be a port number"))?;
                let from = get("SMTP_FROM")
                    .ok_or_else(|| bad("SMTP_FROM", "is required when SMTP_HOST is set"))?;
                Some(SmtpConfig {
                    host,
                    port,
                    username: get("SMTP_USERNAME"),
                    password: match get("SMTP_PASSWORD_FILE") {
                        Some(path) => Some(
                            std::fs::read_to_string(&path)
                                .map_err(|_| bad("SMTP_PASSWORD_FILE", "cannot be read"))?
                                .trim()
                                .to_owned(),
                        ),
                        None => get("SMTP_PASSWORD"),
                    },
                    from,
                    tls,
                })
            }
        };

        Ok(Config {
            http_address,
            data_dir: PathBuf::from(get("DATA_DIR").unwrap_or_else(|| "/data".into())),
            web_dir: PathBuf::from(get("WEB_DIR").unwrap_or_else(|| "/app/web".into())),
            public_origin,
            cookie_secure,
            timezone,
            smtp,
            dev: flag(get("ELSE_DEV").as_deref(), "ELSE_DEV")?,
            trust_proxy: flag(get("TRUST_PROXY").as_deref(), "TRUST_PROXY")?,
        })
    }
}
