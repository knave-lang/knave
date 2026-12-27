use crate::core::{BindingId, ReferenceKind};
use crate::ownership::ChangedLocals;
use crate::types::TypedExpr;

#[derive(Clone, Copy)]
pub(super) struct HeldLoan {
    root: BindingId,
    kind: ReferenceKind,
}

impl HeldLoan {
    pub(super) fn new(root: BindingId, kind: ReferenceKind) -> Self {
        Self { root, kind }
    }

    pub(super) fn is_broken_by(&self, value: &TypedExpr) -> bool {
        value.mentions_local(self.root)
            && (self.kind == ReferenceKind::Mutable
                || ChangedLocals::in_value(value).contains(self.root))
    }
}
