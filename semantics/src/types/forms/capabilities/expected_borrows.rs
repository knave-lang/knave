use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

pub(in crate::types) trait ExpectedBorrows {
    fn fit_borrow(&mut self, value: TypedExpr, expected: &Type) -> TypedExpr;
}
