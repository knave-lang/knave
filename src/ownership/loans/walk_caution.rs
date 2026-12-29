use crate::types::{ClosureHolders, Type, TypedExpr};

pub trait WalkCaution {
    fn closure_holders(&self) -> ClosureHolders;

    fn may_hide_a_borrow(&self, ty: &Type) -> bool;

    fn may_leave_temporaries(&self, callee: &TypedExpr) -> bool;

    fn lends_by_default(&self) -> bool;
}
