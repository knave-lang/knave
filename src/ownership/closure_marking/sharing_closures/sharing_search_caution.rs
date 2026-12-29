use crate::ownership::loans::{HiddenBorrows, WalkCaution};
use crate::types::{ClosureHolders, RustTypeTable, TemplateBorrows, Type, TypedExpr, TypedProgram};

pub struct SharingSearchCaution<'p> {
    rust_types: &'p RustTypeTable,
    hidden: HiddenBorrows<'p>,
    templates: &'p TemplateBorrows,
}

impl<'p> SharingSearchCaution<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            rust_types: program.declarations.types().rust_types(),
            hidden: HiddenBorrows::new(program),
            templates: &program.templates.borrows,
        }
    }

    pub fn may_hold_an_argument(&self, result: &Type) -> bool {
        self.closure_holders().include(result, self.rust_types) || self.may_hide_a_borrow(result)
    }
}

impl WalkCaution for SharingSearchCaution<'_> {
    fn closure_holders(&self) -> ClosureHolders {
        ClosureHolders::AnyOpaque
    }

    fn may_hide_a_borrow(&self, ty: &Type) -> bool {
        self.hidden.may_be_in(ty)
    }

    fn may_leave_temporaries(&self, callee: &TypedExpr) -> bool {
        self.templates.is_template(callee)
    }

    fn lends_by_default(&self) -> bool {
        true
    }
}
