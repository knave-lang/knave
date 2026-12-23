use super::bound_closures::BoundClosures;
use super::known_closure::KnownClosure;
use crate::types::{Borrow, PassedCall, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Default)]
pub struct FollowedCalls {
    followed: usize,
    lost: bool,
}

impl FollowedCalls {
    const MOST_FOLLOWED: usize = 64;

    pub fn may_lose_the_item(&self) -> bool {
        self.lost
    }

    pub fn note(&mut self, expr: &TypedExpr) {
        self.lost |= Self::may_store_or_call_back(expr);
    }

    fn may_store_or_call_back(expr: &TypedExpr) -> bool {
        matches!(expr.kind, TypedExprKind::Assign(_))
            || PassedCall::of(expr)
                .is_some_and(|call| call.arguments.iter().any(Self::changes_or_calls))
    }

    fn changes_or_calls(argument: &TypedArgument) -> bool {
        argument.borrow == Borrow::Mutable
            || matches!(argument.value.ty, Type::Function(..) | Type::Mut(..))
    }

    pub fn follow<'w>(
        &mut self,
        callee: &'w TypedExpr,
        bound: &BoundClosures<'w>,
    ) -> Vec<KnownClosure<'w>> {
        if Self::names_a_function(callee) {
            return Vec::new();
        }
        let closures = bound.closures_of(callee).unwrap_or_default();
        self.followed += closures.len();
        if closures.is_empty() || self.followed > Self::MOST_FOLLOWED {
            self.lost = true;
            return Vec::new();
        }
        closures
    }

    fn names_a_function(callee: &TypedExpr) -> bool {
        matches!(&callee.kind, TypedExprKind::Leaf(leaf) if !matches!(leaf, TypedLeaf::Local(_)))
    }
}
