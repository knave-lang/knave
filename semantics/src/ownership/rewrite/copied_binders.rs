use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::{
    Type, TypedBinder, TypedBodyItem, TypedExpr, TypedExprKind, TypedLeaf, TypedMatch,
};

#[derive(Default)]
pub(super) struct CopiedBinders {
    types: FxHashMap<BindingId, Type>,
}

impl CopiedBinders {
    pub(super) fn add(&mut self, binder: &TypedBinder) {
        self.types.insert(binder.binding, binder.ty.clone());
    }

    pub(super) fn copy_in(&self, matched: &mut TypedMatch) {
        for arm in &mut matched.arms {
            for item in &mut arm.body.items {
                match item {
                    TypedBodyItem::Let(_, value) => self.copy_reads(value),
                    TypedBodyItem::Expr(expr) => self.copy_reads(expr),
                }
            }
        }
    }

    fn copy_reads(&self, expr: &mut TypedExpr) {
        if let TypedExprKind::Leaf(TypedLeaf::Local(binding)) = &expr.kind
            && let Some(owned) = self.types.get(binding)
        {
            expr.kind = TypedExprKind::Deref(Box::new(expr.clone()));
            expr.ty = owned.clone();
            return;
        }
        for child in expr.children_mut() {
            self.copy_reads(child);
        }
    }
}
