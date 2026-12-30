use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

pub(in crate::types) trait ExpectedBorrows {
    fn fit_borrow(&mut self, value: TypedExpr, expected: &Type) -> TypedExpr;
    fn fit_result_of_an_earlier_round(&mut self, value: TypedExpr, expected: &Type) -> TypedExpr;
}
