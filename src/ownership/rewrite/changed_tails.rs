use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::{BindingId, ReferenceKind};
use crate::types::{Borrow, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedMatch};

pub(super) struct ChangedTails<'r> {
    param_types: &'r FxHashMap<BindingId, Type>,
    copies: &'r FxHashSet<BindingId>,
    lent: &'r FxHashSet<BindingId>,
}

impl<'r> ChangedTails<'r> {
    pub(super) fn new(
        param_types: &'r FxHashMap<BindingId, Type>,
        copies: &'r FxHashSet<BindingId>,
        lent: &'r FxHashSet<BindingId>,
    ) -> Self {
        Self {
            param_types,
            copies,
            lent,
        }
    }

    pub(super) fn lend_in(&self, arguments: &mut [TypedArgument]) {
        for argument in arguments {
            if argument.borrow == Borrow::Shared
                && matches!(argument.value.kind, TypedExprKind::Control(_))
            {
                self.lend_ends_of(&mut argument.value);
            }
        }
    }

    pub(super) fn can_lend(&self, matched: &TypedMatch) -> bool {
        self.lends_every_end_of(&matched.value) && self.changes_an_end_of(&matched.value)
    }

    fn lends_every_end_of(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Control(control) => {
                (control.tails().into_iter()).all(|tail| self.lends_every_end_of(tail))
            }
            _ => self.is_shared(value) || self.is_changed(value),
        }
    }

    fn changes_an_end_of(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Control(control) => {
                (control.tails().into_iter()).any(|tail| self.changes_an_end_of(tail))
            }
            _ => self.is_changed(value),
        }
    }

    fn is_changed(&self, value: &TypedExpr) -> bool {
        self.changed_type_of(value).is_some() || self.is_lent(value)
    }

    fn is_lent(&self, value: &TypedExpr) -> bool {
        matches!(&value.kind, TypedExprKind::Leaf(TypedLeaf::Local(local)) if self.lent.contains(local))
    }

    fn is_shared(&self, value: &TypedExpr) -> bool {
        matches!(self.parameter_type_of(value), Some(Type::Ref(..)))
    }

    fn changed_type_of(&self, value: &TypedExpr) -> Option<&'r Type> {
        match (&value.kind, self.parameter_type_of(value)) {
            (TypedExprKind::Leaf(TypedLeaf::Local(local)), Some(Type::Mut(_, referent)))
                if !self.copies.contains(local) =>
            {
                Some(referent)
            }
            _ => None,
        }
    }

    fn parameter_type_of(&self, value: &TypedExpr) -> Option<&'r Type> {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => self.param_types.get(local),
            _ => None,
        }
    }

    pub(super) fn lend_to(&self, matched: &mut TypedMatch) {
        self.lend_ends_of(&mut matched.value);
        Self::share_the_type_of(&mut matched.value);
    }

    fn lend_ends_of(&self, value: &mut TypedExpr) {
        if let TypedExprKind::Control(control) = &mut value.kind {
            (control.tails_mut().into_iter()).for_each(|tail| self.lend_ends_of(tail));
        } else if let Some(referent) = self.changed_type_of(value) {
            value.kind = TypedExprKind::Borrow(ReferenceKind::Shared, Box::new(value.clone()));
            value.ty = Type::shared(referent.clone());
        }
    }

    fn share_the_type_of(value: &mut TypedExpr) {
        if let TypedExprKind::Control(control) = &mut value.kind {
            (control.tails_mut().into_iter()).for_each(Self::share_the_type_of);
            value.ty = Type::shared(value.ty.clone());
        }
    }
}
