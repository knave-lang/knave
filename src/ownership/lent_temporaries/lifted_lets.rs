use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Default)]
pub(super) struct LiftedLets(FxHashSet<BindingId>);

impl LiftedLets {
    pub(super) fn of(value: &TypedExpr) -> Self {
        let mut lifted = Self::default();
        lifted.collect(value);
        lifted
    }

    fn collect(&mut self, value: &TypedExpr) {
        if let TypedExprKind::Control(TypedControl::Block(block)) = &value.kind {
            self.collect_from(block);
        }
    }

    fn collect_from(&mut self, block: &TypedBlock) {
        for item in &block.items {
            match item {
                TypedBodyItem::Let(binder, value) => {
                    self.0.insert(binder.binding);
                    self.collect(value);
                }
                TypedBodyItem::Expr(_) => {}
            }
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn include(&self, local: &TypedExpr) -> bool {
        matches!(&local.kind, TypedExprKind::Leaf(TypedLeaf::Local(binding)) if self.0.contains(binding))
    }
}
