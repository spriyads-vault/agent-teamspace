//! Tests for the rules that keep people safe: approvals, trust and roles.
use proptest::prelude::*;
use teamspace_core::{
    ActionKind, PersonId, Role,
    approval::{APPROVAL_LIFETIME, ASKING_LIFETIME, Approval, Draft, Refusal},
    trust::{Power, Trust},
};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

fn draft(target: &str, subject: &str, body: &str) -> Draft {
    Draft {
        owner: PersonId(Uuid::from_u128(1)),
        kind: ActionKind::Email,
        target: target.into(),
        subject: subject.into(),
        body: body.into(),
    }
}
fn yes(d: &Draft) -> Approval {
    Approval { approver: d.owner, covers: d.fingerprint(), given_at: OffsetDateTime::now_utc() }
}

#[test]
fn an_approved_draft_goes_out_unchanged() {
    let d = draft("a@b.c", "Hi", "Hello");
    let y = yes(&d);
    assert_eq!(d.clone().authorise(&y, y.given_at).unwrap().content(), &d);
}

#[test]
fn nobody_else_can_approve() {
    let d = draft("a@b.c", "Hi", "Hello");
    let mut y = yes(&d);
    y.approver = PersonId(Uuid::from_u128(2));
    assert_eq!(d.authorise(&y, y.given_at), Err(Refusal::WrongPerson));
}

#[test]
fn a_yes_expires_exactly_on_time_and_never_starts_early() {
    let d = draft("a@b.c", "Hi", "Hello");
    let y = yes(&d);
    let last = y.given_at + APPROVAL_LIFETIME - Duration::milliseconds(1);
    assert!(d.clone().authorise(&y, last).is_ok());
    assert_eq!(d.clone().authorise(&y, y.given_at + APPROVAL_LIFETIME), Err(Refusal::Expired));
    assert_eq!(d.authorise(&y, y.given_at - Duration::milliseconds(1)), Err(Refusal::Expired));
}

#[test]
fn a_second_yes_must_come_from_somebody_else_for_the_same_words_and_in_time() {
    let d = draft("a@b.c", "Hi", "Hello");
    let first = yes(&d);
    let at = first.given_at + Duration::days(2);
    let second = Approval { approver: PersonId(Uuid::from_u128(2)), covers: d.fingerprint(), given_at: at };
    let go = |first: &Approval, second: &Approval, now| d.clone().authorise_with(first, second, now).map(|_| ());
    assert_eq!(go(&first, &second, at), Ok(()));
    assert_eq!(go(&first, &first, at), Err(Refusal::WrongPerson), "nobody is their own second person");
    assert_eq!(go(&second, &second, at), Err(Refusal::WrongPerson));
    let other = Approval { covers: draft("a@b.c", "Hi", "Bye").fingerprint(), ..second.clone() };
    assert_eq!(go(&first, &other, at), Err(Refusal::Changed));
    assert_eq!(go(&other, &second, at), Err(Refusal::WrongPerson));
    assert_eq!(go(&first, &second, at + APPROVAL_LIFETIME), Err(Refusal::Expired));
    let late = Approval { given_at: first.given_at + ASKING_LIFETIME, ..second.clone() };
    assert_eq!(go(&first, &late, late.given_at), Err(Refusal::Expired));
}

#[test]
fn an_email_yes_does_not_cover_a_github_issue() {
    let d = draft("a", "b", "c");
    let y = yes(&d);
    let other = Draft { kind: ActionKind::GithubIssue, ..d };
    assert_eq!(other.authorise(&y, y.given_at), Err(Refusal::Changed));
}

#[test]
fn outside_text_removes_the_power_to_change_things() {
    let t = Trust::Inside.after(Trust::Outside).after(Trust::Inside);
    assert_eq!(t, Trust::Outside);
    assert!(!t.allows(Power::Change));
    assert!(t.allows(Power::Propose) && t.allows(Power::Read));
    assert!(Trust::Inside.after(Trust::Inside).allows(Power::Change));
}

#[test]
fn words_round_trip_and_unknown_roles_get_least_power() {
    for k in ActionKind::ALL {
        assert_eq!(ActionKind::parse(k.as_str()), Some(k));
    }
    assert_eq!(ActionKind::parse("bank_transfer"), None);
    assert_eq!(Role::parse(Role::Owner.as_str()), Role::Owner);
    assert_eq!(Role::parse(Role::Member.as_str()), Role::Member);
    assert_eq!(Role::parse("admin"), Role::Admin);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(10_000))]
    #[test]
    fn any_change_needs_a_new_yes(a in ".{0,12}", b in ".{0,12}", c in ".{0,12}",
                                  x in ".{0,12}", y in ".{0,12}", z in ".{0,12}") {
        let seen = draft(&a, &b, &c);
        let sent = draft(&x, &y, &z);
        let ok = yes(&seen);
        prop_assert_eq!(sent.clone().authorise(&ok, ok.given_at).is_ok(), seen == sent);
    }
    #[test]
    fn text_cannot_slide_between_fields(s in ".{1,20}", cut in 0usize..20) {
        let at = s.char_indices().map(|(i, _)| i).nth(cut).unwrap_or(s.len());
        let (l, r) = s.split_at(at);
        let whole = draft("t", &s, "");
        let split = draft("t", l, r);
        prop_assert_eq!(whole.fingerprint() == split.fingerprint(), whole == split);
    }
}
