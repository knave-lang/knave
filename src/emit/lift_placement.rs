use super::lifted_temporaries::LiftedTemporaries;
use super::lifted_temporary::LiftedTemporary;
use super::tree_position::TreePosition;
use crate::types::TypedExpr;
use crate::types::owners::TemporaryScope;

pub trait LiftPlacement {
    fn inner_scope(&self) -> TemporaryScope;

    fn position(&self) -> &TreePosition;

    fn temporary<'e>(&self, node: &'e TypedExpr) -> &'e TypedExpr;

    fn take(&self, root: &mut TypedExpr, name: String) -> LiftedTemporary;

    fn place(&self, temporary: LiftedTemporary, temporaries: &mut LiftedTemporaries);
}
