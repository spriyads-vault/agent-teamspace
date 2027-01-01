//! Who may use which agent for what. An owner or admin chooses in Settings, for
//! every agent, for one agent, and for a role. The strictest choice wins.

use serde_json::Value;
use teamspace_core::Role;
use teamspace_store::{Error, Scope, actions::Action};

use crate::error::ApiError;

/// Who wrote a reply that waits in the inbox. It follows the rules for every
/// agent and for the role.
pub const PREPARED: &str = "teamspace";

/// Ordered from loose to strict, so the strictest is the largest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rule {
    /// As usual. Sending still waits for the person's own yes.
    Free,
    /// An owner or admin must say yes too. Only sending can have this.
    Admin,
    Never,
}

/// What kind of thing a tool does. `None` for what is always allowed, which is
/// stopping.
#[must_use]
pub fn group(tool: &str) -> Option<&'static str> {
    match tool {
        "search" | "read_page" => Some("read"),
        "create_page" | "edit_page" | "suggest_decision" => Some("write"),
        "draft_email" | "draft_code_item" => Some("send"),
        _ => None,
    }
}

/// The rule for an agent that works for someone with this role.
#[must_use]
pub fn rule(prefs: &Value, agent: &str, role: Role, group: &str) -> Rule {
    let role = format!("role:{}", role.as_str());
    let one = |v: Option<&Value>| match v.and_then(|v| v.get(group)).and_then(Value::as_str) {
        Some("never") => Rule::Never,
        Some("admin") if group == "send" => Rule::Admin,
        _ => Rule::Free,
    };
    let rules = prefs.get("rules");
    let of = |name: &str| one(rules.and_then(|r| r.get(name)));
    let strictest = one(prefs.get("agents")).max(of(&format!("agent:{agent}"))).max(of(&role));
    // An owner or admin is the second person already.
    if strictest == Rule::Admin && role != "role:member" { Rule::Free } else { strictest }
}

#[must_use]
pub fn may_use(prefs: &Value, agent: &str, role: Role, tool: &str) -> bool {
    group(tool).is_none_or(|g| rule(prefs, agent, role, g) != Rule::Never)
}

/// The rule for sending a draft now. What people write themselves is theirs.
///
/// # Errors
/// If the database fails.
pub async fn for_draft(s: &mut Scope, a: &Action) -> Result<Rule, Error> {
    if a.agent.is_none() && a.run_id.is_none() {
        return Ok(Rule::Free);
    }
    let role = Role::parse(&s.person_by_id(a.owner_id).await?.role);
    let prefs = s.workspace().await?.prefs;
    Ok(rule(&prefs, a.agent.as_deref().unwrap_or_default(), role, "send"))
}

/// Saves only what [`rule`] understands. A choice with a typing mistake would
/// look strict on the screen and do nothing.
///
/// # Errors
/// If a name or a choice is unknown.
pub fn check(prefs: &Value) -> Result<(), ApiError> {
    let bad = || ApiError::bad("That is not a choice for what agents may do.");
    let choices = |v: &Value, for_all: bool| {
        v.as_object().is_some_and(|o| {
            o.iter().all(|(group, choice)| match (group.as_str(), choice.as_str()) {
                ("read" | "write", Some("always" | "never")) | ("send", Some("ask" | "admin" | "never")) => true,
                // Fixed for everyone: paying asks, private messages stay closed.
                ("pay", Some("ask" | "never")) | ("dm", Some("never")) => for_all,
                _ => false,
            })
        })
    };
    if let Some(all) = prefs.get("agents")
        && !choices(all, true)
    {
        return Err(bad());
    }
    let Some(rules) = prefs.get("rules") else { return Ok(()) };
    let rules = rules.as_object().ok_or_else(bad)?;
    let known = |n: &str| {
        matches!(n, "role:member" | "role:admin")
            || n.strip_prefix("agent:").is_some_and(|a| !a.is_empty() && a.len() <= 40)
    };
    if rules.len() > 40 || !rules.iter().all(|(n, v)| known(n) && choices(v, false)) {
        return Err(bad());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_strictest_choice_wins() {
        let p = json!({"agents":{"send":"admin"}, "rules":{"agent:grok":{"read":"never"}, "role:member":{"write":"never"}}});
        let r = |agent, role, group| rule(&p, agent, role, group);
        assert_eq!(r("grok", Role::Owner, "read"), Rule::Never);
        assert_eq!(r("claude", Role::Member, "read"), Rule::Free);
        assert_eq!(r("claude", Role::Member, "write"), Rule::Never);
        assert_eq!(r("claude", Role::Owner, "write"), Rule::Free);
        assert_eq!((r("claude", Role::Member, "send"), r("claude", Role::Admin, "send")), (Rule::Admin, Rule::Free));
        assert!(may_use(&p, "grok", Role::Member, "stop_for_conflict"), "an agent may always stop");
        assert!(may_use(&json!({}), "claude", Role::Member, "draft_email"));
    }
}
