use super::lifted_temporary::LiftedTemporary;
use crate::types::TypedExpr;
use crate::types::owners::TemporaryScope;

pub trait LiftPlacement {
    fn inner_scope(&self) -> TemporaryScope;

    fn take(&self, root: &mut TypedExpr, name: String) -> LiftedTemporary;
}
