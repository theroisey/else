//! Authentication: session extractors and the write guard.

pub mod mail_template;
pub mod mailer;
pub mod otp;
pub mod session;

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use subtle::ConstantTimeEq;

use crate::app::AppState;
use crate::error::ApiError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Admin,
    Partner,
    Client,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Admin => "admin",
            Role::Partner => "partner",
            Role::Client => "client",
        }
    }

    pub fn parse(s: &str) -> Option<Role> {
        match s {
            "admin" => Some(Role::Admin),
            "partner" => Some(Role::Partner),
            "client" => Some(Role::Client),
            _ => None,
        }
    }
}

/// The identity a request acts as (real user or the viewed user).
#[derive(Debug, Clone)]
pub struct Identity {
    pub user_id: String,
    pub role: Role,
    pub client_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ViewAs {
    pub user_id: String,
    pub role: Role,
    pub client_id: Option<String>,
}

/// Authenticated caller, re-read from the DB on every request.
#[derive(Debug, Clone)]
pub struct Actor {
    pub user_id: String,
    pub role: Role,
    pub client_id: Option<String>,
    pub session_id: String,
    pub csrf: String,
    pub view_as: Option<ViewAs>,
    /// "METHOD /path" of the write being served (set by `Writer`), scoping its request_id.
    pub write_scope: String,
}

impl Actor {
    /// The identity whose data is shown: the viewed user in view-as mode, else the caller.
    pub fn effective(&self) -> Identity {
        match &self.view_as {
            Some(v) => Identity {
                user_id: v.user_id.clone(),
                role: v.role,
                client_id: v.client_id.clone(),
            },
            None => Identity {
                user_id: self.user_id.clone(),
                role: self.role,
                client_id: self.client_id.clone(),
            },
        }
    }
}

impl FromRequestParts<AppState> for Actor {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let token = session::token_from_headers(&parts.headers).ok_or(ApiError::Unauthorized)?;
        let (actor, slid) = session::authenticate(&state.db, token).await?;
        if slid && let Some(signal) = parts.extensions.get::<session::SlideSignal>() {
            signal.0.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        Ok(actor)
    }
}

/// Requires the `Origin` header to equal `PUBLIC_ORIGIN` exactly.
pub fn require_origin(headers: &axum::http::HeaderMap, state: &AppState) -> Result<(), ApiError> {
    let origin = headers
        .get("origin")
        .and_then(|v| v.to_str().ok())
        .ok_or(ApiError::BadOrigin)?;
    if origin != state.config.public_origin {
        return Err(ApiError::BadOrigin);
    }
    Ok(())
}

/// Checks Origin and CSRF for a write. Does not check view-as.
fn check_origin_and_csrf(parts: &Parts, state: &AppState, actor: &Actor) -> Result<(), ApiError> {
    require_origin(&parts.headers, state)?;
    let csrf = parts
        .headers
        .get("x-csrf")
        .map(|v| v.as_bytes())
        .ok_or(ApiError::BadCsrf)?;
    if !bool::from(csrf.ct_eq(actor.csrf.as_bytes())) {
        return Err(ApiError::BadCsrf);
    }
    Ok(())
}

/// An `Actor` allowed to write: exact Origin, session CSRF and not in view-as mode.
#[derive(Debug, Clone)]
pub struct Writer(Actor);

impl Writer {
    pub fn actor(&self) -> &Actor {
        &self.0
    }
}

impl FromRequestParts<AppState> for Writer {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let actor = Actor::from_request_parts(parts, state).await?;
        check_origin_and_csrf(parts, state, &actor)?;
        if actor.view_as.is_some() {
            return Err(ApiError::ReadOnly);
        }
        let mut actor = actor;
        actor.write_scope = format!("{} {}", parts.method, parts.uri.path());
        Ok(Writer(actor))
    }
}

/// A write that is allowed in view-as mode (only leaving view-as). Still checks Origin and CSRF.
#[derive(Debug, Clone)]
pub struct ViewAsExit(Actor);

impl ViewAsExit {
    pub fn actor(&self) -> &Actor {
        &self.0
    }
}

impl FromRequestParts<AppState> for ViewAsExit {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let actor = Actor::from_request_parts(parts, state).await?;
        check_origin_and_csrf(parts, state, &actor)?;
        Ok(ViewAsExit(actor))
    }
}
