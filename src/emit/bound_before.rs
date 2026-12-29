use super::lift_placement::LiftPlacement;
use super::lifted_temporaries::LiftedTemporaries;
use super::lifted_temporary::LiftedTemporary;
use super::tree_position::TreePosition;
use crate::types::owners::TemporaryScope;
use crate::types::{RustLeaf, TypedExpr};

pub struct BoundBefore {
    owner: TreePosition,
}

impl BoundBefore {
    pub fn new(owner: TreePosition) -> Self {
        Self { owner }
    }
}

impl LiftPlacement for BoundBefore {
    fn inner_scope(&self) -> TemporaryScope {
        TemporaryScope::Binding
    }

    fn position(&self) -> &TreePosition {
        &self.owner
    }

    fn temporary<'e>(&self, node: &'e TypedExpr) -> &'e TypedExpr {
        node
    }

    fn take(&self, root: &mut TypedExpr, name: String) -> LiftedTemporary {
        let node = self.owner.node_mut(root);
        let named = RustLeaf::new(name.as_str()).typed(node.ty.clone(), node.span);
        LiftedTemporary::bound(name, std::mem::replace(node, named))
    }

    fn place(&self, temporary: LiftedTemporary, temporaries: &mut LiftedTemporaries) {
        temporaries.move_all_outside_and_bind(temporary);
    }
}
