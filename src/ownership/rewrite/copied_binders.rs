use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::{Type, TypedBinder, TypedExpr, TypedExprKind, TypedLeaf, TypedMatch};

#[derive(Default)]
pub(super) struct CopiedBinders(FxHashMap<BindingId, Type>);

impl CopiedBinders {
    pub(super) fn insert(&mut self, binder: &TypedBinder) {
        self.0.insert(binder.binding, binder.ty.clone());
    }

    pub(super) fn read_in(&self, matched: &mut TypedMatch) {
        matched
            .arms
            .iter_mut()
            .flat_map(|arm| arm.body.expressions_mut())
            .for_each(|body| self.read(body));
    }

    fn read(&self, expr: &mut TypedExpr) {
        if let TypedExprKind::Leaf(TypedLeaf::Local(binding)) = &expr.kind
            && let Some(owned) = self.0.get(binding)
        {
            *expr = TypedExpr {
                kind: TypedExprKind::Deref(Box::new(expr.clone())),
                ty: owned.clone(),
                span: expr.span,
            };
            return;
        }
        for child in expr.children_mut() {
            self.read(child);
        }
    }
}
