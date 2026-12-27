use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::types::{
    Type, TypedArm, TypedExpr, TypedExprKind, TypedLeaf, TypedMatch, TypedPatternKind,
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
        let TypedExprKind::Leaf(TypedLeaf::Local(param)) = matched.value.kind else {
            return None;
        };
        match param_types.get(&param) {
            Some(Type::Mut(_, referent)) => Some(Self {
                matched,
                param,
                referent: referent.as_ref().clone(),
            }),
            _ => None,
        }
    }

    pub(super) fn reads_a_copy(&self, copy_binders: &FxHashSet<BindingId>) -> bool {
        self.binds_only(copy_binders) && self.binds_whole_or_uses_the_place()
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
        let value = &mut self.matched.value;
        **value = TypedExpr {
            kind: TypedExprKind::Deref(value.clone()),
            ty: self.referent,
            span: value.span,
        };
    }

    pub(super) fn takes_the_place_apart(&self) -> bool {
        !self.matched.arms.iter().any(Self::binds_whole)
    }
}
