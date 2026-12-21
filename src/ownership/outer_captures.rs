use rustc_hash::FxHashSet;

use super::loans::CaptureUses;
use crate::core::{BindingId, ReferenceKind};
use crate::types::{CopyRules, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};

pub struct OuterCaptures<'a> {
    owned: &'a FxHashSet<BindingId>,
    copy: &'a CopyRules<'a>,
}

impl<'a> OuterCaptures<'a> {
    pub fn new(owned: &'a FxHashSet<BindingId>, copy: &'a CopyRules<'a>) -> Self {
        Self { owned, copy }
    }

    pub fn may_be_copied_by(&self, closure: &TypedLambda) -> bool {
        !self.changes_any(closure) && self.all_copy(closure)
    }

    fn changes_any(&self, closure: &TypedLambda) -> bool {
        CaptureUses::in_body_of(closure)
            .into_iter()
            .any(|captured| {
                captured.kind == ReferenceKind::Mutable && self.is_outer(captured.place.root())
            })
    }

    fn all_copy(&self, closure: &TypedLambda) -> bool {
        closure
            .body
            .expressions()
            .all(|expr| self.reads_only_copy_values(expr))
    }

    fn reads_only_copy_values(&self, expr: &TypedExpr) -> bool {
        match expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) if self.is_outer(binding) => {
                self.copy.is_copy(&expr.ty)
            }
            _ => expr
                .children()
                .into_iter()
                .all(|child| self.reads_only_copy_values(child)),
        }
    }

    fn is_outer(&self, binding: BindingId) -> bool {
        !self.owned.contains(&binding)
    }
}
