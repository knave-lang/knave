use super::fields::FieldReadSelection;
use super::traits::TraitTable;
use super::ty::{Bound, Type};
use super::unification::{Unifier, UnifyError};
use crate::source::Span;

pub(super) struct ArgumentAdoption<'a> {
    unifier: &'a mut Unifier,
    traits: &'a TraitTable,
}

impl<'a> ArgumentAdoption<'a> {
    pub(super) fn new(unifier: &'a mut Unifier, traits: &'a TraitTable) -> Self {
        Self { unifier, traits }
    }

    pub(super) fn adopt(
        &mut self,
        bound: &Bound,
        argument: &Type,
        span: Span,
    ) -> Result<(), UnifyError> {
        let Some(expected) = &bound.argument else {
            return Ok(());
        };
        match self.unifier.unify(expected, argument, span) {
            Err(_) if FieldReadSelection::waits_for_open_read(self.traits, bound) => Ok(()),
            adopted => adopted,
        }
    }
}
