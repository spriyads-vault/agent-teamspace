//! Teamspace's rules. No database, no network, no clock of its own.

pub mod approval;
pub mod trust;

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// One company.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WorkspaceId(pub Uuid);

/// One person inside a company.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PersonId(pub Uuid);

/// What a person may change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Role {
    Owner,
    /// Can change settings, people and connections, but not owners.
    Admin,
    Member,
}

impl Role {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Admin => "admin",
            Self::Member => "member",
        }
    }
    /// Unknown words get the least power.
    #[must_use]
    pub fn parse(s: &str) -> Self {
        match s {
            "owner" => Self::Owner,
            "admin" => Self::Admin,
            _ => Self::Member,
        }
    }
}

/// The kinds of thing that can leave the company.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ActionKind {
    Email,
    GithubIssue,
    GithubComment,
    GitlabIssue,
    GitlabComment,
}

impl ActionKind {
    pub const ALL: [Self; 5] =
        [Self::Email, Self::GithubIssue, Self::GithubComment, Self::GitlabIssue, Self::GitlabComment];
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Email => "email",
            Self::GithubIssue => "github_issue",
            Self::GithubComment => "github_comment",
            Self::GitlabIssue => "gitlab_issue",
            Self::GitlabComment => "gitlab_comment",
        }
    }
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == s)
    }
}
