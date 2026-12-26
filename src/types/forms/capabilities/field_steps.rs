use crate::core::FieldLabel;
use crate::diagnostic::Diagnostic;
use crate::types::forms::EnteredField;
use crate::types::ty::Type;

pub(in crate::types) trait FieldSteps {
    fn enter_field(&mut self, owner: &Type, label: &FieldLabel)
    -> Result<EnteredField, Diagnostic>;
}
