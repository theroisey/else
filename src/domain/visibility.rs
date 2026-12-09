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

/// Whose data a request may see, from the effective identity (spec §4).
#[derive(Debug, Clone)]
pub enum Scope {
    All,
    Partner(String),
    Client(String),
}

pub fn scope(actor: &Actor) -> Scope {
    let who = actor.effective();
    match who.role {
        Role::Admin => Scope::All,
        Role::Partner => Scope::Partner(who.user_id),
        Role::Client => Scope::Client(who.client_id.unwrap_or_default()),
    }
}

impl Scope {
    /// Value bound to the `:scope` named parameter that every condition below uses.
    pub fn param(&self) -> &str {
        match self {
            Scope::All => "",
            Scope::Partner(id) | Scope::Client(id) => id,
        }
    }

    pub fn is_client(&self) -> bool {
        matches!(self, Scope::Client(_))
    }
}

// Each condition mentions `:scope` in every branch, so the same parameter list binds
// for all roles.

/// Condition on clients aliased `c`.
pub fn clients_where(scope: &Scope) -> &'static str {
    match scope {
        Scope::All => "(:scope = '' OR 1)",
        Scope::Partner(_) => {
            "EXISTS (SELECT 1 FROM services vs JOIN service_terms vt ON vt.service_id = vs.id
                     WHERE vs.client_id = c.id AND vt.partner_id = :scope)"
        }
        Scope::Client(_) => "c.id = :scope",
    }
}

/// Condition on services aliased `s`.
pub fn services_where(scope: &Scope) -> &'static str {
    match scope {
        Scope::All => "(:scope = '' OR 1)",
        Scope::Partner(_) => {
            "EXISTS (SELECT 1 FROM service_terms vt WHERE vt.service_id = s.id AND vt.partner_id = :scope)"
        }
        Scope::Client(_) => "s.client_id = :scope",
    }
}

/// Condition on charges aliased `ch`.
pub fn charges_where(scope: &Scope) -> &'static str {
    match scope {
        Scope::All => "(:scope = '' OR 1)",
        Scope::Partner(_) => "ch.partner_id = :scope",
        Scope::Client(_) => "ch.client_id = :scope",
    }
}

/// Condition on requests aliased `r`: partners see their clients' requests (spec §4).
pub fn requests_where(scope: &Scope) -> &'static str {
    match scope {
        Scope::All => "(:scope = '' OR 1)",
        Scope::Partner(_) => {
            "EXISTS (SELECT 1 FROM services vs JOIN service_terms vt ON vt.service_id = vs.id
                     WHERE vs.client_id = r.client_id AND vt.partner_id = :scope)"
        }
        Scope::Client(_) => "r.client_id = :scope",
    }
}

/// Condition on files aliased `f`: the same rule on the file's client.
pub fn files_where(scope: &Scope) -> &'static str {
    match scope {
        Scope::All => "(:scope = '' OR 1)",
        Scope::Partner(_) => {
            "EXISTS (SELECT 1 FROM services vs JOIN service_terms vt ON vt.service_id = vs.id
                     WHERE vs.client_id = f.client_id AND vt.partner_id = :scope)"
        }
        Scope::Client(_) => "f.client_id = :scope",
    }
}

/// Partner condition shared by the work helpers: `own` is the owner or assignee column,
/// `client` the item's optional client column.
macro_rules! work_where {
    ($own:literal, $client:literal) => {
        concat!(
            "(",
            $own,
            " = :scope OR (",
            $client,
            " IS NOT NULL AND EXISTS (
                SELECT 1 FROM services vs JOIN service_terms vt ON vt.service_id = vs.id
                WHERE vs.client_id = ",
            $client,
            " AND vt.partner_id = :scope)))"
        )
    };
}

/// Condition on tasks aliased `t` (spec §4: own tasks and those of the partner's clients).
/// Clients never see work items.
pub fn tasks_where(scope: &Scope) -> &'static str {
    match scope {
        Scope::All => "(:scope = '' OR 1)",
        Scope::Partner(_) => work_where!("t.assignee_id", "t.client_id"),
        Scope::Client(_) => "(0 AND :scope = :scope)",
    }
}

/// Condition on reminders aliased `m`. Reminders are personal: a partner sees only their own
/// (demo `P.tasks`), even when one names a client they share.
pub fn reminders_where(scope: &Scope) -> &'static str {
    match scope {
        Scope::All => "(:scope = '' OR 1)",
        Scope::Partner(_) => "m.owner_id = :scope",
        Scope::Client(_) => "(0 AND :scope = :scope)",
    }
}

/// Condition on recurring tasks aliased `g`: a partner sees only rules assigned to them
/// (demo `P.tasks`).
pub fn recurring_where(scope: &Scope) -> &'static str {
    match scope {
        Scope::All => "(:scope = '' OR 1)",
        Scope::Partner(_) => "g.assignee_id = :scope",
        Scope::Client(_) => "(0 AND :scope = :scope)",
    }
}
