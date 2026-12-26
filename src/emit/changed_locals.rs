use super::owner_rules::OwnerRules;
use super::store_target::StoreTarget;
use crate::core::BindingId;
use crate::types::owners::MentionedLocals;
use crate::types::{Borrow, PassedCall, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Clone, Copy)]
pub struct ChangedLocals<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl<'r, 'p> ChangedLocals<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn of_callee<'e>(self, callee: &TypedExpr) -> Option<StoreTarget<'e>> {
        let may_change = match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(_) | TypedLeaf::Rust(_)) => false,
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => {
                self.may_change_elsewhere(*local, &callee.ty)
            }
            _ => true,
        };
        may_change.then_some(StoreTarget::Elsewhere)
    }

    pub fn of_captures<'e>(self, function: &'e TypedExpr) -> Vec<StoreTarget<'e>> {
        match PassedCall::of(function) {
            Some(call) => (call.arguments.iter())
                .flat_map(|argument| self.of_argument(argument))
                .chain(self.of_captures(call.callee))
                .collect(),
            None => self.of_callee(function).into_iter().collect(),
        }
    }

    pub fn of_argument(self, argument: &TypedArgument) -> Vec<StoreTarget<'_>> {
        let held = self.rules.held_borrows();
        let writes =
            argument.borrow == Borrow::Mutable || held.may_write_through(&argument.value.ty);
        let is_changed = |ty: &Type| held.may_hold(ty) && (writes || held.may_change_inside(ty));
        let locals = MentionedLocals::of(&argument.value).into_iter();
        locals
            .filter_map(|(local, mention)| match &mention.ty {
                ty if self.may_change_elsewhere(local, ty) => Some(StoreTarget::Through(local)),
                ty => is_changed(ty).then_some(StoreTarget::Local(local, ty)),
            })
            .collect()
    }

    fn may_change_elsewhere(self, local: BindingId, ty: &Type) -> bool {
        match ty {
            Type::Function(..) => self.rules.locals().may_be_a_changing_closure(local),
            _ => self.rules.held_borrows().may_write_through(ty),
        }
    }
}
