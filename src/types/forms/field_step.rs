use super::entered_field::EnteredField;
use super::updated_owner::UpdatedOwner;
use super::{FieldStepTyping, FieldSteps};
use crate::core::{BindingId, FieldLabel};
use crate::diagnostic::Diagnostic;
use crate::types::fields::FieldOwnerProblems;
use crate::types::problems::TypeProblems;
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
        if matches!(owner, Type::Var(_)) {
            self.require_a_declaring_struct(context)?;
        }
        let labels = [self.label];
        let updated = UpdatedOwner::new(&labels, self.label.span);
        let (binding, arguments) = updated.resolve(context, &owner, self.label.span)?;
        let fields = context.instantiated_fields(binding, &arguments);
        match (fields.into_iter()).find(|(name, _)| *name == self.label.name) {
            Some((_, ty)) => Ok(EnteredField { owner: binding, ty }),
            None => Err(self.unknown_in(context, binding)),
        }
    }

    fn require_a_declaring_struct<C: FieldStepTyping>(
        &self,
        context: &C,
    ) -> Result<(), Diagnostic> {
        if context.structs_with_fields(&[self.label]).is_empty() {
            let similar = context.closest_declared_field(&self.label.name);
            return Err(FieldOwnerProblems::undeclared(self.label, similar));
        }
        Ok(())
    }

    fn unknown_in<C: FieldStepTyping>(&self, context: &C, owner: BindingId) -> Diagnostic {
        let similar = context.closest_field_of(owner, &self.label.name);
        TypeProblems::unknown_field(&context.binding_name(owner), self.label, similar)
    }
}
