use crate::ownership::call_ties::CallTies;
use crate::ownership::kept_by_result::KeptByResult;
use crate::ownership::loans::HiddenBorrows;
use crate::ownership::result_ties::ResultTies;
use crate::types::{
    ClosureHolders, PassedCall, RustTypeTable, TemplateBorrows, TemplateTies, Type, TypedExpr,
    TypedProgram,
};

pub struct HolderResultTies<'p> {
    known: ResultTies<'p>,
    rust_types: &'p RustTypeTable,
    hidden: HiddenBorrows<'p>,
    templates: &'p TemplateBorrows,
}

impl<'p> HolderResultTies<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            known: ResultTies::new(program),
            rust_types: program.declarations.types().rust_types(),
            hidden: HiddenBorrows::new(program),
            templates: &program.template_borrows,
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

    fn leaves_temporaries(&self, callee: &TypedExpr) -> bool {
        self.templates.is_template(callee)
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

    #[test]
    fn a_trait_object_may_hide_a_borrow() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) kept (the (box shown) (box (->glimpse :view (as-str name))))) (delay (fn () (len name))))"
            ),
            [false]
        );
    }

    #[test]
    fn an_opaque_type_over_a_borrow_may_hide_another() {
        assert_eq!(
            SharingFixture::moves(
                "(word (ref str))",
                "(let (name (str word) sent (the (sink (ref str)) (collecting)) first (send sent word)) (println first (send sent (as-str name))) (let (size (delay (fn () (len name)))) (println (send sent word)) size))"
            ),
            [false]
        );
    }

    #[test]
    fn a_function_passed_beside_a_borrow_stores_none() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) measure (fn (text) (len text))) (println (measured-by measure (as-str name))) (let (size (delay (fn () (len name)))) (println (measured-by measure word)) size))"
            ),
            [false, true]
        );
    }
}
