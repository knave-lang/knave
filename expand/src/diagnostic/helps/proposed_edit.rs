use crate::core::{BindingId, TypeExpr};
use crate::diagnostic::Help;

#[derive(Clone, Debug)]
pub struct ProposedEdit {
    help: Help,
    function: BindingId,
    types: Vec<(BindingId, TypeExpr)>,
}

impl ProposedEdit {
    pub fn new(help: Help, function: BindingId, types: Vec<(BindingId, TypeExpr)>) -> Self {
        Self {
            help,
            function,
            types,
        }
    }

    pub fn help(&self) -> &Help {
        &self.help
    }

    pub fn types(&self) -> &[(BindingId, TypeExpr)] {
        &self.types
    }

    pub fn is_the_edit_of(&self, other: &Self) -> bool {
        self.help == other.help
    }

    pub fn changes_one_of(&self, functions: &[BindingId]) -> bool {
        functions.contains(&self.function)
    }

    pub fn shares_a_parameter_with(&self, other: &Self) -> bool {
        (self.types.iter()).any(|(typed, _)| other.types.iter().any(|(other, _)| typed == other))
    }
}
