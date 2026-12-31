use crate::source::Span;
use crate::types::fields::FieldReadSelection;
use crate::types::traits::TraitTable;
use crate::types::ty::{Bound, Type};
use crate::types::unification::{Unifier, UnifyError};

pub(in crate::types) struct ArgumentAdoption<'a> {
    unifier: &'a mut Unifier,
    traits: &'a TraitTable,
}

impl<'a> ArgumentAdoption<'a> {
    pub(in crate::types) fn new(unifier: &'a mut Unifier, traits: &'a TraitTable) -> Self {
        Self { unifier, traits }
    }

    pub(in crate::types) fn adopt(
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
