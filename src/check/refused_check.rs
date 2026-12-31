use super::checked_program::CheckedProgram;
use super::refused::Refused;
use super::refused_typing::RefusedTyping;
use crate::types::{InferredCopies, LearnedFacts, RefusedRun};

pub(super) type RefusedCheck = Refused<RefusedTyping, Box<CheckedProgram>>;

impl RefusedCheck {
    pub(super) fn unless_owned(checked: CheckedProgram) -> Result<CheckedProgram, Self> {
        if checked.ownership.is_refused() {
            return Err(Self::Ownership(Box::new(checked)));
        }
        Ok(checked)
    }

    pub(super) fn held(self) -> Result<CheckedProgram, RefusedTyping> {
        match self {
            Self::Typing(refused) => Err(refused),
            Self::Ownership(refused) => Ok(*refused),
        }
    }

    pub(super) fn known_beside(&self, learned: &LearnedFacts) -> LearnedFacts {
        learned.knowing(match self {
            Self::Typing(refused) => refused.run.unreached.clone(),
            Self::Ownership(refused) => refused.learned.unreached().clone(),
        })
    }

    pub(super) fn repeated_copies(&self) -> Option<&InferredCopies> {
        match self {
            Self::Typing(_) => None,
            Self::Ownership(refused) => Some(&refused.ownership.needed_copies.repeated),
        }
    }
}

impl From<RefusedRun> for RefusedCheck {
    fn from(run: RefusedRun) -> Self {
        Self::Typing(run.into())
    }
}
