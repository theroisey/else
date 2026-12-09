use roisey_else::auth::{Identity, Role};
use roisey_else::domain::requests::*;

fn who(id: &str, role: Role, client: Option<&str>) -> Identity {
    Identity {
        user_id: id.into(),
        role,
        client_id: client.map(Into::into),
    }
}
fn admin(id: &str) -> Identity {
    who(id, Role::Admin, None)
}
fn partner(id: &str) -> Identity {
    who(id, Role::Partner, None)
}
fn client(id: &str, c: &str) -> Identity {
    who(id, Role::Client, Some(c))
}

fn facts(target: Target, partner_id: Option<&str>, opened_by: Option<&str>) -> ReqFacts {
    ReqFacts {
        client_id: "C".into(),
        opened_by: opened_by.map(Into::into),
        target,
        partner_id: partner_id.map(Into::into),
        assignee_id: partner_id.map(Into::into),
        status: Status::New,
    }
}

fn cand(id: &str, role: Role, client: Option<&str>, sees: bool) -> Candidate {
    Candidate {
        user_id: id.into(),
        role,
        client_id: client.map(Into::into),
        sees_client: sees,
    }
}

fn candidates() -> Vec<Candidate> {
    vec![
        cand("cu1", Role::Client, Some("C"), true),
        cand("cu2", Role::Client, Some("C"), true),
        cand("cx", Role::Client, Some("X"), false),
        cand("p1", Role::Partner, None, true),
        cand("p2", Role::Partner, None, false),
        cand("a1", Role::Admin, None, true),
        cand("a2", Role::Admin, None, true),
    ]
}

#[test]
fn handler_and_requester_side() {
    let r = facts(Target::Partner, Some("p1"), Some("c-user"));
    assert!(can_handle(&admin("a1"), &r));
    assert!(can_handle(&partner("p1"), &r));
    assert!(!can_handle(&partner("p2"), &r));
    assert!(!can_handle(&client("u9", "C"), &r));
    assert!(
        requester_side(&client("u9", "C"), &r),
        "any user of the firm"
    );
    assert!(!requester_side(&client("u9", "X"), &r), "another firm");
    assert!(
        requester_side(
            &partner("c-user"),
            &facts(Target::Dev, None, Some("c-user"))
        ),
        "the opener"
    );
    assert!(!requester_side(&admin("a1"), &r));
}

#[test]
fn status_changes_follow_the_flow() {
    use Status::*;
    assert!(status_change_allowed(New, Info));
    assert!(status_change_allowed(Info, Working));
    assert!(status_change_allowed(Review, New));
    for to in [Approval, Done, Cancelled] {
        assert!(!status_change_allowed(Working, to));
    }
    for from in [Approval, Done, Cancelled] {
        assert!(!status_change_allowed(from, Working));
    }
    assert!(is_closed(Done) && is_closed(Cancelled) && !is_closed(Approval));
    assert_eq!(Status::parse("approval"), Some(Approval));
    assert_eq!(Approval.as_str(), "approval");
}

#[test]
fn recipients_follow_section_7() {
    let r = facts(Target::Dev, None, Some("cu1"));
    let c = candidates();
    assert_eq!(
        recipients(Event::Message, &r, &c, "cu1"),
        ["a1", "a2", "cu2", "p1"]
    );
    let r = ReqFacts {
        target: Target::Partner,
        partner_id: Some("p1".into()),
        assignee_id: Some("p1".into()),
        ..r
    };
    assert_eq!(recipients(Event::Delivered, &r, &c, "p1"), ["cu1", "cu2"]);
    let r = ReqFacts {
        target: Target::Partner,
        partner_id: Some("p1".into()),
        assignee_id: Some("a2".into()),
        ..r
    };
    assert_eq!(
        recipients(Event::Message, &r, &c, "cu1"),
        ["a2", "cu2", "p1"],
        "an admin assignee on a partner request"
    );
    let r = ReqFacts {
        target: Target::Dev,
        partner_id: None,
        assignee_id: Some("a2".into()),
        ..r
    };
    assert_eq!(recipients(Event::Assigned, &r, &c, "a1"), ["a2"]);
    assert!(recipients(Event::Assigned, &r, &c, "a2").is_empty());
}
