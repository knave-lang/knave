use super::lift_placement::LiftPlacement;
use super::lifted_temporaries::LiftedTemporaries;
use super::lifted_temporary::LiftedTemporary;
use super::tree_position::TreePosition;
use crate::types::owners::TemporaryScope;
use crate::types::{Type, TypedExpr};

pub struct CopiedPart {
    part: TreePosition,
    held: Type,
    placement: Box<dyn LiftPlacement>,
}

impl CopiedPart {
    pub fn new(part: TreePosition, held: Type, placement: Box<dyn LiftPlacement>) -> Self {
        Self {
            part,
            held,
            placement,
        }
    }
}

impl LiftPlacement for CopiedPart {
    fn inner_scope(&self) -> TemporaryScope {
        self.placement.inner_scope()
    }

    fn value_scope(&self) -> TemporaryScope {
        TemporaryScope::Binding
    }

    fn position(&self) -> &TreePosition {
        self.placement.position()
    }

    fn take(&self, root: &mut TypedExpr, name: String) -> LiftedTemporary {
        self.part.node_mut(root).ty = self.held.clone();
        self.placement.take(root, name)
    }

    fn place(&self, temporary: LiftedTemporary, temporaries: &mut LiftedTemporaries) {
        self.placement.place(temporary, temporaries);
    }
}
