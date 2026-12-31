use super::ProposedEdit;
use crate::core::BindingId;

#[derive(Clone, Debug, Default)]
pub struct ProposedEdits {
    edits: Vec<ProposedEdit>,
    lenders: Vec<BindingId>,
    are_at_their_parameter: bool,
}

impl ProposedEdits {
    pub fn at_their_parameter(edits: Vec<ProposedEdit>) -> Self {
        Self {
            edits,
            lenders: Vec::new(),
            are_at_their_parameter: true,
        }
    }

    pub fn elsewhere(edits: Vec<ProposedEdit>) -> Self {
        Self {
            edits,
            lenders: Vec::new(),
            are_at_their_parameter: false,
        }
    }

    pub fn for_a_value_given_to(self, lenders: Vec<BindingId>) -> Self {
        Self { lenders, ..self }
    }

    pub fn concern(&self, edit: &ProposedEdit) -> bool {
        !self.edits.is_empty() || self.lenders.contains(&edit.function)
    }

    pub fn iter(&self) -> impl Iterator<Item = &ProposedEdit> {
        self.edits.iter()
    }

    pub fn are_at_their_parameter(&self) -> bool {
        self.are_at_their_parameter
    }
}
