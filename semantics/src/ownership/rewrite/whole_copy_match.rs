use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedMatch};

pub(super) struct WholeCopyMatch<'b> {
    copy_binders: &'b FxHashSet<BindingId>,
}

impl<'b> WholeCopyMatch<'b> {
    pub(super) fn new(copy_binders: &'b FxHashSet<BindingId>) -> Self {
        Self { copy_binders }
    }

    pub(super) fn includes(&self, matched: &TypedMatch) -> bool {
        (matched.arms.iter())
            .filter_map(|arm| arm.pattern.name())
            .any(|binder| self.copy_binders.contains(&binder.binding))
    }

    pub(super) fn copy_out(reference: &mut TypedExpr, value: Type) {
        reference.kind = TypedExprKind::Deref(Box::new(reference.clone()));
        reference.ty = value;
    }
}
