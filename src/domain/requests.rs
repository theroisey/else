//! Request rules (spec §7): who handles, who answers, which status changes and who is notified.

use serde::{Deserialize, Serialize};

use crate::auth::{Identity, Role};

macro_rules! str_enum {
    ($(#[$m:meta])* $name:ident { $($v:ident => $s:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($v),+ }

        impl $name {
            pub fn as_str(self) -> &'static str {
                match self { $($name::$v => $s),+ }
            }
            pub fn parse(s: &str) -> Option<Self> {
                match s { $($s => Some($name::$v),)+ _ => None }
            }
        }
    };
}

str_enum!(Status { New => "new", Review => "review", Working => "working", Info => "info",
    Approval => "approval", Done => "done", Cancelled => "cancelled" });
str_enum!(Target { Dev => "dev", Partner => "partner" });
str_enum!(ReqType { Bug => "bug", Change => "change", New => "new", Ads => "ads", Question => "question" });
str_enum!(Priority { Normal => "normal", Urgent => "urgent" });
str_enum!(
    /// Notification events; `as_str` is the stored notification kind.
    Event { Created => "created", Message => "message", Delivered => "delivered",
        Approved => "approved", Revision => "revision", Assigned => "assigned",
        Handover => "handover" }
);

/// What the rules need to know about one request.
#[derive(Debug, Clone)]
pub struct ReqFacts {
    pub client_id: String,
    pub opened_by: Option<String>,
    pub target: Target,
    pub partner_id: Option<String>,
    pub assignee_id: Option<String>,
    pub status: Status,
}

/// Handler: an admin, or the partner named on a `partner` request.
pub fn can_handle(who: &Identity, r: &ReqFacts) -> bool {
    match who.role {
        Role::Admin => true,
        Role::Partner => {
            r.target == Target::Partner && r.partner_id.as_deref() == Some(who.user_id.as_str())
        }
        Role::Client => false,
    }
}

/// Requester side: any client user of the request's firm, or the opener.
pub fn requester_side(who: &Identity, r: &ReqFacts) -> bool {
    (who.role == Role::Client && who.client_id.as_deref() == Some(r.client_id.as_str()))
        || r.opened_by.as_deref() == Some(who.user_id.as_str())
}

/// A handler may move freely between `new`, `review`, `working` and `info`. `approval`,
/// `done` and `cancelled` are reached only through delivery, approval and cancel.
pub fn status_change_allowed(from: Status, to: Status) -> bool {
    use Status::*;
    let free = |s| matches!(s, New | Review | Working | Info);
    free(from) && free(to)
}

pub fn is_closed(s: Status) -> bool {
    matches!(s, Status::Done | Status::Cancelled)
}

/// A user who might receive a notification. Disabled users are filtered out before this.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub user_id: String,
    pub role: Role,
    pub client_id: Option<String>,
    /// For partners: the request's client is visible to them.
    pub sees_client: bool,
}

/// Recipients per spec §7, sorted and distinct, never the actor.
pub fn recipients(
    event: Event,
    r: &ReqFacts,
    candidates: &[Candidate],
    actor_id: &str,
) -> Vec<String> {
    let assignee = r.assignee_id.as_deref();
    let mut out: Vec<String> = candidates
        .iter()
        .filter(|c| c.user_id != actor_id)
        .filter(|c| {
            if event == Event::Assigned {
                return assignee == Some(c.user_id.as_str());
            }
            // A handover reaches the side that now handles the request, never the client.
            if event == Event::Handover {
                return match c.role {
                    Role::Client => false,
                    Role::Partner => r.partner_id.as_deref() == Some(c.user_id.as_str()),
                    Role::Admin => r.target == Target::Dev || assignee == Some(c.user_id.as_str()),
                };
            }
            match c.role {
                Role::Client => c.client_id.as_deref() == Some(r.client_id.as_str()),
                Role::Partner => c.sees_client,
                Role::Admin => r.target == Target::Dev || assignee == Some(c.user_id.as_str()),
            }
        })
        .map(|c| c.user_id.clone())
        .collect();
    out.sort();
    out.dedup();
    out
}
