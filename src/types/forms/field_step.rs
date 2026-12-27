use super::entered_field::EnteredField;
use super::updated_owner::UpdatedOwner;
use super::{FieldStepTyping, FieldSteps};
use crate::core::{BindingId, FieldLabel};
use crate::diagnostic::Diagnostic;
use crate::types::problems::{PathProblems, TypeProblems};
use crate::types::ty::Type;

struct FieldStep<'e> {
    label: &'e FieldLabel,
}

impl<C: FieldStepTyping> FieldSteps for C {
    fn enter_field(
        &mut self,
        owner: &Type,
        label: &FieldLabel,
    ) -> Result<EnteredField, Diagnostic> {
        FieldStep { label }.enter(self, owner)
    }
}

impl FieldStep<'_> {
    fn enter<C: FieldStepTyping>(
        &self,
        context: &mut C,
        owner: &Type,
    ) -> Result<EnteredField, Diagnostic> {
        let owner = context.shallow(owner);
        let labels = [self.label];
        let updated = UpdatedOwner::new(&labels, self.label.span, PathProblems::borrowed_struct);
        let (binding, arguments) = updated.resolve(context, &owner, self.label.span)?;
        let fields = context.instantiated_fields(binding, &arguments);
        match (fields.into_iter()).find(|(name, _)| *name == self.label.name) {
            Some((_, ty)) => Ok(EnteredField { owner: binding, ty }),
            None => Err(self.unknown_in(context, binding)),
        }
    }

    fn unknown_in<C: FieldStepTyping>(&self, context: &C, owner: BindingId) -> Diagnostic {
        let similar = context.closest_field_of(owner, &self.label.name);
        TypeProblems::unknown_field(&context.binding_name(owner), self.label, similar)
    }
}
