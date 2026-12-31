//! What an agent may do. Reading text from outside lowers its power.

/// Where the text an agent has read came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Trust {
    /// Only text written by people in the company.
    #[default]
    Inside,
    /// Something a stranger could have written, such as a GitHub issue.
    Outside,
}

/// What a tool does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Power {
    /// Looks something up.
    Read,
    /// Prepares something for a person to approve, or a new private page.
    Propose,
    /// Changes something the company already has.
    Change,
}

impl Trust {
    /// Trust only ever goes down during a run.
    #[must_use]
    pub fn after(self, read: Self) -> Self {
        if self == Self::Outside || read == Self::Outside { Self::Outside } else { Self::Inside }
    }

    #[must_use]
    pub fn allows(self, power: Power) -> bool {
        self == Self::Inside || power != Power::Change
    }
}
