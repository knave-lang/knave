use crate::core::BindingId;
use crate::types::{TypedBinder, TypedBlock, TypedExpr};

pub(super) struct BoundLocal {
    local: BindingId,
}

impl BoundLocal {
    pub(super) fn new(local: BindingId) -> Self {
        Self { local }
    }

    pub(super) fn is_bound_in(&self, value: &TypedExpr) -> bool {
        self.is_among(value.binders())
            || (value.children().into_iter()).any(|child| self.is_bound_in(child))
    }

    pub(super) fn is_bound_in_block(&self, block: &TypedBlock) -> bool {
        block.items.iter().any(|item| {
            self.is_among(item.as_let().map(|(binder, _)| binder)) || self.is_bound_in(item.expr())
        })
    }

    pub(super) fn is_among<'b>(&self, binders: impl IntoIterator<Item = &'b TypedBinder>) -> bool {
        (binders.into_iter()).any(|binder| binder.binding == self.local)
    }
}
