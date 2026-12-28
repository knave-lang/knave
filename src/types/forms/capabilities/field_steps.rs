use crate::core::FieldLabel;
use crate::diagnostic::Diagnostic;
use crate::types::forms::{EnteredField, PlaceType};
use crate::types::ty::Type;

pub(in crate::types) trait FieldSteps {
    fn enter_field_of_base(
        &mut self,
        base: &PlaceType,
        label: &FieldLabel,
    ) -> Result<EnteredField, Diagnostic>;
    fn enter_field(&mut self, owner: &Type, label: &FieldLabel)
    -> Result<EnteredField, Diagnostic>;
}
