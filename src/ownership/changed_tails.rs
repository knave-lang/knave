use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::{BindingId, ReferenceKind};
use crate::types::{
    Borrow, Type, TypedArgument, TypedControl, TypedExpr, TypedExprKind, TypedLeaf,
};

pub(super) struct ChangedTails<'r> {
    param_types: &'r FxHashMap<BindingId, Type>,
    copies: &'r FxHashSet<BindingId>,
}

impl<'r> ChangedTails<'r> {
    pub(super) fn new(
        param_types: &'r FxHashMap<BindingId, Type>,
        copies: &'r FxHashSet<BindingId>,
    ) -> Self {
        Self {
            param_types,
            copies,
        }
    }

    pub(super) fn lend_in(&self, arguments: &mut [TypedArgument]) {
        for argument in arguments {
            if argument.borrow == Borrow::Shared
                && let TypedExprKind::Control(control) = &mut argument.value.kind
            {
                self.lend_tails_of(control);
            }
        }
    }

    fn lend_tails_of(&self, control: &mut TypedControl) {
        for tail in control.tails_mut() {
            match &mut tail.kind {
                TypedExprKind::Control(nested) => self.lend_tails_of(nested),
                TypedExprKind::Leaf(TypedLeaf::Local(local)) if self.lends(*local) => {
                    Self::lend(tail);
                }
                _ => {}
            }
        }
    }

    fn lends(&self, local: BindingId) -> bool {
        matches!(self.param_types.get(&local), Some(Type::Mut(..))) && !self.copies.contains(&local)
    }

    fn lend(tail: &mut TypedExpr) {
        tail.kind = TypedExprKind::Borrow(ReferenceKind::Shared, Box::new(tail.clone()));
        tail.ty = Type::shared(tail.ty.referent().clone());
    }
}
