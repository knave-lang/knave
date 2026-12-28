use crate::core::BindingId;
use crate::ownership::call_result_sources::CallResultSources;
use crate::ownership::held_parts::HeldParts;
use crate::ownership::promoted_constants::PromotedConstants;
use crate::types::owners::BuiltParts;
use crate::types::{Type, TypedExpr, TypedProgram};

pub struct Lenders<'p> {
    pub program: &'p TypedProgram,
    pub sources: CallResultSources<'p>,
    pub holders: HeldParts<'p>,
    pub parts: &'p BuiltParts<'p>,
    pub constants: PromotedConstants<'p>,
}

impl Lenders<'_> {
    pub fn build_a_temporary(&self, value: &TypedExpr) -> bool {
        !value.is_place() && !self.constants.is_promoted(value)
    }

    pub fn store_a_view(&self, holder: &Type) -> bool {
        match holder {
            Type::Named(_, arguments) => (arguments.iter())
                .any(|stored| stored.is_held_as_view() || self.store_a_view(stored)),
            Type::Ref(_, referent) | Type::Mut(_, referent) => self.store_a_view(referent),
            _ => false,
        }
    }

    pub fn borrow_parameter(&self, binding: BindingId) -> bool {
        self.program.ownership.parameter_modes.borrows(binding)
    }
}
