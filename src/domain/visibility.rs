//! Per-role access helpers. Visibility is enforced on the server; the UI only mirrors it.

use crate::auth::Actor;
pub use crate::auth::Role;
use crate::error::ApiError;

/// Admin-only endpoints. Uses the effective identity, so view-as sees what the viewed user sees.
pub fn require_admin(actor: &Actor) -> Result<(), ApiError> {
    if actor.role == Role::Admin && actor.effective().role == Role::Admin {
        Ok(())
    } else {
        Err(ApiError::Forbidden)
    }
}
