use super::dropped_value::DroppedValue;
use super::promoted_definitions::PromotedDefinitions;
use crate::types::{TypedExpr, TypedProgram};

#[derive(Clone, Copy)]
pub(super) struct BuiltValues<'p> {
    definitions: PromotedDefinitions<'p>,
}

impl<'p> BuiltValues<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            definitions: PromotedDefinitions::new(program),
        }
    }

    pub fn dropped(
        &self,
        borrowed: &TypedExpr,
        builds_a_value: impl Fn(&TypedExpr) -> bool,
    ) -> Option<DroppedValue> {
        if self.definitions.names_an_inlined_template(borrowed) {
            Some(DroppedValue::InlinedTemplate(borrowed.span))
        } else {
            builds_a_value(borrowed).then_some(DroppedValue::Temporary(borrowed.span))
        }
    }
}
