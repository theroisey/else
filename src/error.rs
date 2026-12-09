//! API error type: fixed status + `{"error":"<code>"}` body. Raw errors are logged, never sent.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

use crate::db::DbError;

#[derive(Debug)]
pub enum ApiError {
    Unauthorized,
    Forbidden,
    ReadOnly,
    BadOrigin,
    BadCsrf,
    NotFound,
    Invalid(&'static str),
    Conflict(&'static str),
    TooLarge(&'static str),
    RateLimited,
    Internal,
}

impl ApiError {
    pub fn status(&self) -> StatusCode {
        match self {
            ApiError::Unauthorized => StatusCode::UNAUTHORIZED,
            ApiError::Forbidden | ApiError::ReadOnly | ApiError::BadOrigin | ApiError::BadCsrf => {
                StatusCode::FORBIDDEN
            }
            ApiError::NotFound => StatusCode::NOT_FOUND,
            ApiError::Invalid(_) => StatusCode::UNPROCESSABLE_ENTITY,
            ApiError::Conflict(_) => StatusCode::CONFLICT,
            ApiError::TooLarge(_) => StatusCode::PAYLOAD_TOO_LARGE,
            ApiError::RateLimited => StatusCode::TOO_MANY_REQUESTS,
            ApiError::Internal => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            ApiError::Unauthorized => "unauthorized",
            ApiError::Forbidden => "forbidden",
            ApiError::ReadOnly => "read_only",
            ApiError::BadOrigin => "bad_origin",
            ApiError::BadCsrf => "bad_csrf",
            ApiError::NotFound => "not_found",
            ApiError::Invalid(c) | ApiError::Conflict(c) | ApiError::TooLarge(c) => c,
            ApiError::RateLimited => "rate_limited",
            ApiError::Internal => "internal",
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status(), Json(json!({ "error": self.code() }))).into_response()
    }
}

/// Database trigger codes that are business-rule conflicts, not server faults.
const TRIGGER_CODES: &[&str] = &[
    "append_only",
    "exceeds_remaining",
    "exceeds_payment",
    "charge_has_payments",
    "charge_cancelled",
    "charge_terms_frozen",
];

impl From<DbError> for ApiError {
    fn from(e: DbError) -> Self {
        if let Some(code) = e.constraint_code()
            && let Some(known) = TRIGGER_CODES.iter().find(|c| **c == code)
        {
            return ApiError::Conflict(known);
        }
        tracing::error!(error = %e, "database error");
        ApiError::Internal
    }
}

impl From<rusqlite::Error> for ApiError {
    fn from(e: rusqlite::Error) -> Self {
        ApiError::from(DbError::from(e))
    }
}

/// JSON body extractor whose rejection is a fixed `422 {"error":"invalid_body"}`.
pub struct ApiJson<T>(pub T);

impl<S, T> axum::extract::FromRequest<S> for ApiJson<T>
where
    S: Send + Sync,
    T: serde::de::DeserializeOwned,
{
    type Rejection = ApiError;

    async fn from_request(req: axum::extract::Request, state: &S) -> Result<Self, ApiError> {
        <Json<T> as axum::extract::FromRequest<S>>::from_request(req, state)
            .await
            .map(|Json(v)| ApiJson(v))
            .map_err(|_| ApiError::Invalid("invalid_body"))
    }
}

impl From<crate::domain::money::MoneyError> for ApiError {
    fn from(_: crate::domain::money::MoneyError) -> Self {
        ApiError::Internal
    }
}
