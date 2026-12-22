use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

pub(in crate::types) trait ExpectedBorrows {
    fn fit_borrow(&self, value: TypedExpr, expected: &Type) -> TypedExpr;
}
