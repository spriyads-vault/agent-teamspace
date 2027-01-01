//! A yes covers one exact message. Change a word and a new yes is needed.

use sha2::{Digest, Sha256};
use time::{Duration, OffsetDateTime};

use crate::{ActionKind, PersonId};

/// How long a yes stays valid.
pub const APPROVAL_LIFETIME: Duration = Duration::minutes(15);

/// How long the first yes may wait for the second one.
pub const ASKING_LIFETIME: Duration = Duration::days(7);

/// Something written by an agent or a person. It cannot be sent in this form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    /// Whose name it goes out under. Only they can approve it.
    pub owner: PersonId,
    pub kind: ActionKind,
    /// An email address, `owner/repo`, or `owner/repo#12`.
    pub target: String,
    pub subject: String,
    pub body: String,
}

/// A fingerprint of everything the person saw when they said yes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fingerprint(pub Vec<u8>);

/// A person's yes, as recorded by the approval screen.
#[derive(Debug, Clone)]
pub struct Approval {
    pub approver: PersonId,
    pub covers: Fingerprint,
    pub given_at: OffsetDateTime,
}

/// Something that may leave. Only [`Draft::authorise`] and
/// [`Draft::authorise_with`] can create one.
#[derive(Debug, PartialEq, Eq)]
pub struct ReadyToSend(Draft);

/// Why a send was refused.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Refusal {
    #[error("It changed after it was approved. Please check it again.")]
    Changed,
    #[error("Only the person it is sent for can approve it.")]
    WrongPerson,
    #[error("The approval is more than 15 minutes old. Please approve it again.")]
    Expired,
}

impl Draft {
    /// Lengths are included so text cannot move between fields unnoticed.
    #[must_use]
    pub fn fingerprint(&self) -> Fingerprint {
        let mut hash = Sha256::new();
        hash.update(self.owner.0.as_bytes());
        for field in [self.kind.as_str(), &self.target, &self.subject, &self.body] {
            hash.update((field.len() as u64).to_be_bytes());
            hash.update(field.as_bytes());
        }
        Fingerprint(hash.finalize().to_vec())
    }

    /// Turns a draft into something that can be sent.
    ///
    /// # Errors
    /// Returns a [`Refusal`] if the yes does not cover this exact draft.
    pub fn authorise(self, yes: &Approval, now: OffsetDateTime) -> Result<ReadyToSend, Refusal> {
        if yes.approver != self.owner {
            return Err(Refusal::WrongPerson);
        }
        if yes.covers != self.fingerprint() {
            return Err(Refusal::Changed);
        }
        let age = now - yes.given_at;
        if age < Duration::ZERO || age >= APPROVAL_LIFETIME {
            return Err(Refusal::Expired);
        }
        Ok(ReadyToSend(self))
    }

    /// For companies where a second person must say yes too. Both must have
    /// seen this exact draft, and nobody can be their own second person.
    ///
    /// # Errors
    /// Returns a [`Refusal`] if either yes does not hold.
    pub fn authorise_with(
        self,
        yes: &Approval,
        second: &Approval,
        now: OffsetDateTime,
    ) -> Result<ReadyToSend, Refusal> {
        if yes.approver != self.owner || second.approver == self.owner {
            return Err(Refusal::WrongPerson);
        }
        let print = self.fingerprint();
        if yes.covers != print || second.covers != print {
            return Err(Refusal::Changed);
        }
        let (waited, age) = (second.given_at - yes.given_at, now - second.given_at);
        if waited < Duration::ZERO || waited >= ASKING_LIFETIME || age < Duration::ZERO || age >= APPROVAL_LIFETIME {
            return Err(Refusal::Expired);
        }
        Ok(ReadyToSend(self))
    }
}

impl ReadyToSend {
    /// The approved content, for the connector that sends it.
    #[must_use]
    pub fn content(&self) -> &Draft {
        &self.0
    }
}
