use super::{ProposedEdit, ProposedEdits};
use crate::core::BindingId;

#[derive(Clone, Debug, Default)]
pub struct OmissionOnceFixed {
    proposed_an_edit: bool,
    functions_given_the_value: Vec<BindingId>,
}

impl OmissionOnceFixed {
    pub fn of(edits: &ProposedEdits, functions_given_the_value: Vec<BindingId>) -> Self {
        Self {
            proposed_an_edit: !edits.is_empty(),
            functions_given_the_value,
        }
    }

    pub fn is_allowed_by<'e>(&self, mut given: impl Iterator<Item = &'e ProposedEdit>) -> bool {
        self.proposed_an_edit
            || given.any(|edit| self.functions_given_the_value.contains(&edit.function))
    }
}
