use rustc_hash::FxHashSet;

use super::lambda_parameters::LambdaParameters;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::owners::MovingOwners;
use crate::types::{CopyingUse, FieldPlace, InferredCopies, Type, TypedBinder, TypedProgram};

pub(super) struct CopiedOwners<'a> {
    moving: &'a MovingOwners<'a>,
    program: &'a TypedProgram,
    locals_of_inferred_type: FxHashSet<BindingId>,
    copies: InferredCopies,
}

impl<'a> CopiedOwners<'a> {
    pub(super) fn new(moving: &'a MovingOwners<'a>, program: &'a TypedProgram) -> Self {
        Self {
            moving,
            program,
            locals_of_inferred_type: FxHashSet::default(),
            copies: InferredCopies::default(),
        }
    }

    pub(super) fn enter_local_if_its_type_is_inferred(&mut self, binder: &TypedBinder) {
        let origins = &self.program.generic_origins;
        if matches!(binder.ty, Type::Generic(owner) if origins.is_inferred(owner)) {
            self.locals_of_inferred_type.insert(binder.binding);
        }
    }

    pub(super) fn may_copy(&self, place: &FieldPlace, parameters: &LambdaParameters) -> bool {
        self.has_an_inferred_type(place.root, parameters)
            && matches!(place.root_type, Type::Generic(owner) if !self.moving.include(*owner))
    }

    fn has_an_inferred_type(&self, owner: BindingId, parameters: &LambdaParameters) -> bool {
        parameters.is_unwritten_here_or_nested(owner)
            || self.locals_of_inferred_type.contains(&owner)
    }

    pub(super) fn record(&mut self, place: &FieldPlace, copied_again: Span) {
        (self.copies).insert(place.root, CopyingUse::Again(copied_again));
    }

    pub(super) fn into_copies(self) -> InferredCopies {
        self.copies
    }
}
