use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::ownership::functions::FunctionTable;
use crate::ownership::subtree::Subtree;
use crate::types::{Type, TypedControl, TypedExpr, TypedExprKind, TypedLeaf, TypedMatch};

#[derive(Default)]
pub(super) struct WholeCopies {
    binders: FxHashSet<BindingId>,
    used_later: FxHashSet<BindingId>,
}

impl WholeCopies {
    pub(super) fn among(copy_binders: &FxHashSet<BindingId>, functions: &FunctionTable) -> Self {
        let mut copies = Self::default();
        for function in functions.definitions() {
            copies.used_later.clear();
            copies.before_all(function.lambda.body.expressions());
        }
        copies
            .binders
            .retain(|binder| copy_binders.contains(binder));
        copies
    }

    pub(super) fn include(&self, matched: &TypedMatch) -> bool {
        (matched.arms.iter())
            .filter_map(|arm| arm.pattern.name())
            .any(|binder| self.binders.contains(&binder.binding))
    }

    pub(super) fn copy_out(reference: &mut TypedExpr, value: Type) {
        reference.kind = TypedExprKind::Deref(Box::new(reference.clone()));
        reference.ty = value;
    }

    fn before(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => {
                self.used_later.insert(*local);
            }
            TypedExprKind::Control(TypedControl::Match(matched)) => self.before_match(matched),
            TypedExprKind::Fn(_) => {
                self.used_later.extend(Self::locals_in(expr));
                self.before_all(expr.children());
            }
            _ => self.before_all(expr.children()),
        }
    }

    fn before_match(&mut self, matched: &TypedMatch) {
        self.before_all((matched.arms.iter()).flat_map(|arm| arm.body.expressions()));
        if let TypedExprKind::Leaf(TypedLeaf::Local(local)) = &matched.value.kind
            && self.used_later.contains(local)
        {
            let whole_binders = matched.arms.iter().filter_map(|arm| arm.pattern.name());
            (self.binders).extend(whole_binders.map(|binder| binder.binding));
        }
        self.before(&matched.value);
    }

    fn before_all<'e>(&mut self, expressions: impl IntoIterator<Item = &'e TypedExpr>) {
        let in_order: Vec<&TypedExpr> = expressions.into_iter().collect();
        for expr in in_order.into_iter().rev() {
            self.before(expr);
        }
    }

    fn locals_in(expr: &TypedExpr) -> impl Iterator<Item = BindingId> {
        (Subtree::of(expr).into_iter()).filter_map(|part| match part.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => Some(local),
            _ => None,
        })
    }
}
