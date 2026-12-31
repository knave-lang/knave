use super::{OmissionOnceFixed, ProposedEdits};
use crate::core::BindingId;

#[derive(Clone, Debug, Default)]
pub struct TrialFacts {
    edits: ProposedEdits,
    omission: OmissionOnceFixed,
}

impl TrialFacts {
    pub fn new(edits: ProposedEdits, functions_given_the_value: Vec<BindingId>) -> Self {
        Self {
            omission: OmissionOnceFixed::of(&edits, functions_given_the_value),
            edits,
        }
    }

    pub fn edits(&self) -> &ProposedEdits {
        &self.edits
    }

    pub fn omission(&self) -> &OmissionOnceFixed {
        &self.omission
    }
}
