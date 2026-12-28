use crate::ownership::call_ties::CallTies;
use crate::ownership::kept_by_result::KeptByResult;
use crate::ownership::loans::HiddenBorrows;
use crate::ownership::result_ties::ResultTies;
use crate::types::{
    ClosureHolders, PassedCall, RustTypeTable, TemplateTies, Type, TypedExpr, TypedProgram,
};

pub struct HolderResultTies<'p> {
    known: ResultTies<'p>,
    rust_types: &'p RustTypeTable,
    hidden: HiddenBorrows<'p>,
}

impl<'p> HolderResultTies<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            known: ResultTies::new(program),
            rust_types: program.declarations.types().rust_types(),
            hidden: HiddenBorrows::new(program),
        }
    }
}

impl CallTies for HolderResultTies<'_> {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies> {
        self.known.of(call)
    }

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult {
        match &callee.ty {
            Type::Function(_, parameters, result)
                if self.closure_holders().include(result, self.rust_types)
                    || self.hidden.may_be_in(result) =>
            {
                KeptByResult::Arguments((0..parameters.len()).collect())
            }
            _ => self.known.kept_by_the_result_of(callee),
        }
    }

    fn closure_holders(&self) -> ClosureHolders {
        ClosureHolders::AnyOpaque
    }

    fn may_hide_a_borrow(&self, ty: &Type) -> bool {
        self.hidden.may_be_in(ty)
    }
}

#[cfg(test)]
mod tests {
    use crate::ownership::closure_marking::sharing_fixture::SharingFixture;

    #[test]
    fn a_rust_type_that_may_hide_a_borrow_keeps_it() {
        assert_eq!(
            SharingFixture::moves(
                "",
                "(let (number (new-cell 5) kept (look number)) (delay (fn () (read number))))"
            ),
            [false]
        );
    }

    #[test]
    fn a_field_that_may_hide_a_borrow_keeps_it() {
        assert_eq!(
            SharingFixture::moves(
                "",
                "(let (number (new-cell 5) kept (guarding number)) (delay (fn () (read number))))"
            ),
            [false]
        );
    }

    #[test]
    fn a_payload_that_may_hide_a_borrow_keeps_it() {
        assert_eq!(
            SharingFixture::moves(
                "",
                "(let (number (new-cell 5) kept (maybe-guarding number)) (delay (fn () (read number))))"
            ),
            [false]
        );
    }

    #[test]
    fn a_recursive_type_that_hides_no_borrow_keeps_none() {
        assert_eq!(
            SharingFixture::moves(
                "",
                "(let (number (new-cell 5) kept (chain-of number)) (delay (fn () (read number))))"
            ),
            [true]
        );
    }

    #[test]
    fn a_prelude_type_that_hides_no_borrow_keeps_none() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) sizes (vec (len name))) (let (size (delay (fn () (len name)))) (println (len sizes)) size))"
            ),
            [true]
        );
    }
}
