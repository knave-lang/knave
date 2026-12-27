use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::{BindingId, ReferenceKind};
use crate::types::{
    Type, TypedArm, TypedControl, TypedExpr, TypedExprKind, TypedLeaf, TypedMatch, TypedPatternKind,
};

pub(super) struct ChangedMatch<'m> {
    matched: &'m mut TypedMatch,
    param: BindingId,
    referent: Type,
}

impl<'m> ChangedMatch<'m> {
    pub(super) fn of(
        matched: &'m mut TypedMatch,
        param_types: &FxHashMap<BindingId, Type>,
    ) -> Option<Self> {
        let param = Self::local_read_by(&matched.value)?;
        match param_types.get(&param) {
            Some(Type::Mut(_, referent)) => Some(Self {
                matched,
                param,
                referent: referent.as_ref().clone(),
            }),
            _ => None,
        }
    }

    fn local_read_by(value: &TypedExpr) -> Option<BindingId> {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => Some(*binding),
            TypedExprKind::Control(TypedControl::Block(block)) => {
                Self::local_read_by(block.tail()?)
            }
            _ => None,
        }
    }

    pub(super) fn reads_a_copy(&self, copy_binders: &FxHashSet<BindingId>) -> bool {
        if self.matches_the_place() {
            self.binds_only(copy_binders) && self.binds_whole_or_uses_the_place()
        } else {
            copy_binders.contains(&self.param)
        }
    }

    fn matches_the_place(&self) -> bool {
        self.matched.value.is_place()
    }

    fn binds_only(&self, copy_binders: &FxHashSet<BindingId>) -> bool {
        let arms = self.matched.arms.iter();
        arms.flat_map(|arm| arm.pattern.binders())
            .all(|binder| copy_binders.contains(&binder.binding))
    }

    fn binds_whole_or_uses_the_place(&self) -> bool {
        let mut arms = self.matched.arms.iter();
        arms.any(|arm| Self::binds_whole(arm) || self.is_used_in(arm))
    }

    fn binds_whole(arm: &TypedArm) -> bool {
        matches!(arm.pattern.kind, TypedPatternKind::Bind(_))
    }

    fn is_used_in(&self, arm: &TypedArm) -> bool {
        let mut body = arm.body.expressions();
        body.any(|expr| expr.mentions_local(self.param))
    }

    pub(super) fn copy_out(self) {
        if self.matches_the_place() {
            let value = &mut self.matched.value;
            **value = TypedExpr {
                kind: TypedExprKind::Deref(value.clone()),
                ty: self.referent,
                span: value.span,
            };
        }
    }

    pub(super) fn lend(self) {
        let binds_whole = self.matched.arms.iter().any(Self::binds_whole);
        if binds_whole || !self.matches_the_place() {
            Self::lend_end_of(&mut self.matched.value, &Type::shared(self.referent));
        }
    }

    fn lend_end_of(value: &mut TypedExpr, lent: &Type) {
        if let TypedExprKind::Control(TypedControl::Block(block)) = &mut value.kind {
            block
                .tail_mut()
                .into_iter()
                .for_each(|tail| Self::lend_end_of(tail, lent));
        } else {
            value.kind = TypedExprKind::Borrow(ReferenceKind::Shared, Box::new(value.clone()));
        }
        value.ty = lent.clone();
    }
}
