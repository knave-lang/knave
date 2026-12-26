use super::kept_argument::KeptArgument;
use super::storage_place::StoragePlace;
use crate::diagnostic::{CodeStage, Diagnostic};

#[derive(Debug)]
pub(super) struct KeptValueReport {
    pub(super) storage: StoragePlace,
    pub(super) places: Vec<StoragePlace>,
    pub(super) arguments: Vec<KeptArgument>,
    pub(super) diagnostic: Option<Diagnostic>,
}

impl KeptValueReport {
    pub(super) fn join(&mut self, other: Self) {
        self.arguments.extend(other.arguments);
        self.places.extend(other.places);
        self.diagnostic = self.diagnostic.take().or(other.diagnostic);
    }

    pub(super) fn shares_an_argument_with(&self, other: &Self) -> bool {
        (self.arguments.iter()).any(|argument| other.arguments.contains(argument))
    }

    pub(super) fn covers(&self, diagnostic: &Diagnostic) -> bool {
        let is_type_error = (diagnostic.code()).is_some_and(|code| CodeStage::TYPES.contains(code));
        is_type_error
            && (self.arguments.iter()).any(|argument| argument.holds(diagnostic.primary().span()))
    }
}
