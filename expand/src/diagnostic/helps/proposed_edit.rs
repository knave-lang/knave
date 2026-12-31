use crate::core::{BindingId, TypeExpr};
use crate::diagnostic::Help;

#[derive(Clone, Debug)]
pub struct ProposedEdit {
    pub help: Help,
    pub function: BindingId,
    pub types: Vec<(BindingId, TypeExpr)>,
}

impl ProposedEdit {
    pub fn is_the_edit_of(&self, other: &Self) -> bool {
        self.help == other.help
    }

    pub fn shares_a_parameter_with(&self, other: &Self) -> bool {
        (self.types.iter()).any(|(typed, _)| other.types.iter().any(|(other, _)| typed == other))
    }
}
