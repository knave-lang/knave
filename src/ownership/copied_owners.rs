use super::lambda_parameters::LambdaParameters;
use crate::source::Span;
use crate::types::owners::MovingOwners;
use crate::types::{FieldPlace, InferredCopies, Type};

pub(super) struct CopiedOwners<'a> {
    moving: &'a MovingOwners<'a>,
    copies: InferredCopies,
}

impl<'a> CopiedOwners<'a> {
    pub(super) fn except(moving: &'a MovingOwners<'a>) -> Self {
        Self {
            moving,
            copies: InferredCopies::default(),
        }
    }

    pub(super) fn may_copy(&self, place: &FieldPlace, parameters: &LambdaParameters) -> bool {
        parameters.is_unwritten_here_or_nested(place.root)
            && matches!(place.root_type, Type::Generic(owner) if !self.moving.include(*owner))
    }

    pub(super) fn record(&mut self, place: &FieldPlace, copied_again: Span) {
        self.copies.copy_again(place.root, copied_again);
    }

    pub(super) fn into_copies(self) -> InferredCopies {
        self.copies
    }
}
