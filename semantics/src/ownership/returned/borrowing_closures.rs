use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{Type, TypedProgram};

pub struct BorrowingClosures<'p> {
    program: &'p TypedProgram,
}

impl<'p> BorrowingClosures<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn owners(&self) -> FxHashSet<BindingId> {
        self.program
            .closure_types
            .iter()
            .filter(|closure| self.can_return_borrow(&closure.ty))
            .map(|closure| closure.definition)
            .collect()
    }

    fn can_return_borrow(&self, closure: &Type) -> bool {
        matches!(closure, Type::Function(_, _, result)
            if result.holds_reference() || self.names_borrowing_type(result))
    }

    fn names_borrowing_type(&self, ty: &Type) -> bool {
        matches!(ty, Type::Named(binding, _) if self.program.definition_holds_borrow(*binding))
            || ty
                .parts()
                .into_iter()
                .any(|part| self.names_borrowing_type(part))
    }
}
