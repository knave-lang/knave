use crate::types::{OpaqueTypes, Type, TypedProgram};

pub(super) struct BorrowingTypes<'p> {
    program: &'p TypedProgram,
}

impl<'p> BorrowingTypes<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn may_include(&self, ty: &Type) -> bool {
        self.program.type_holds_borrow(ty) || self.hide_a_borrow_in(ty)
    }

    pub(super) fn may_include_or_leave_open(&self, ty: &Type) -> bool {
        self.may_include(ty) || Self::is_open(ty)
    }

    pub(super) fn hide_a_borrow_in(&self, ty: &Type) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        matches!(ty, Type::Function(..)) || OpaqueTypes::new(rust_types).occur_in(ty)
    }

    fn is_open(ty: &Type) -> bool {
        matches!(ty, Type::Var(_) | Type::Generic(_)) || ty.parts().into_iter().any(Self::is_open)
    }
}
