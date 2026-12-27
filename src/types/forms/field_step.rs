use super::entered_field::EnteredField;
use super::updated_owner::UpdatedOwner;
use super::{FieldStepTyping, FieldSteps, PlaceType};
use crate::core::{BindingId, FieldLabel};
use crate::diagnostic::Diagnostic;
use crate::types::problems::{BorrowedStruct, PathProblems, TypeProblems};
use crate::types::ty::Type;

struct FieldStep<'e> {
    label: &'e FieldLabel,
    refuse_borrowed: &'e dyn Fn(&BorrowedStruct) -> Diagnostic,
}

impl<C: FieldStepTyping> FieldSteps for C {
    fn enter_field_of_base(
        &mut self,
        base: &PlaceType,
        label: &FieldLabel,
    ) -> Result<EnteredField, Diagnostic> {
        let refuse_borrowed =
            |borrowed: &BorrowedStruct| PathProblems::borrowed_base(borrowed, base.span);
        let step = FieldStep {
            label,
            refuse_borrowed: &refuse_borrowed,
        };
        step.enter(self, &base.ty)
    }

    fn enter_field(
        &mut self,
        owner: &Type,
        label: &FieldLabel,
    ) -> Result<EnteredField, Diagnostic> {
        let refuse_borrowed =
            |borrowed: &BorrowedStruct| PathProblems::borrowed_inside(borrowed.name(), label.span);
        let step = FieldStep {
            label,
            refuse_borrowed: &refuse_borrowed,
        };
        step.enter(self, owner)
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
        let updated = UpdatedOwner::new(&labels, self.label.span, self.refuse_borrowed);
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
