use super::ProposedEdit;

#[derive(Clone, Debug, Default)]
pub struct ProposedEdits {
    edits: Vec<ProposedEdit>,
    are_at_their_parameter: bool,
}

impl ProposedEdits {
    pub fn at_their_parameter(edits: Vec<ProposedEdit>) -> Self {
        Self {
            edits,
            are_at_their_parameter: true,
        }
    }

    pub fn elsewhere(edits: Vec<ProposedEdit>) -> Self {
        Self {
            edits,
            are_at_their_parameter: false,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.edits.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &ProposedEdit> {
        self.edits.iter()
    }

    pub fn are_at_their_parameter(&self) -> bool {
        self.are_at_their_parameter
    }
}
