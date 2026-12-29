use super::owned_clones::OwnedClones;
use crate::core::BindingId;
use crate::ownership::call_result_sources::CallResultSources;
use crate::ownership::held_parts::HeldParts;
use crate::ownership::promoted_constants::PromotedConstants;
use crate::types::owners::{BuiltParts, LetBlockLiteral};
use crate::types::{ReturnedValues, TypedExpr, TypedProgram};

pub struct Lenders<'p> {
    pub program: &'p TypedProgram,
    pub sources: CallResultSources<'p>,
    pub holders: HeldParts<'p>,
    pub parts: &'p BuiltParts<'p>,
    pub constants: PromotedConstants<'p>,
    pub clones: OwnedClones<'p>,
}

impl Lenders<'_> {
    pub fn build_a_temporary(&self, value: &TypedExpr) -> bool {
        let emitted = LetBlockLiteral::of(value).unwrap_or(value);
        !value.is_place() && !self.constants.is_promoted(emitted)
    }

    pub fn chosen_values<'e>(&self, value: &'e TypedExpr) -> Option<Vec<&'e TypedExpr>> {
        ReturnedValues::new(self.program).chosen_values(value)
    }

    pub fn borrow_parameter(&self, binding: BindingId) -> bool {
        self.program.ownership.parameter_modes.borrows(binding)
    }
}
