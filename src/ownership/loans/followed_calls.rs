use super::called_closures::CalledClosures;
use super::closures_by_name::ClosuresByName;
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
        PassedCall::of(expr).is_some_and(|call| call.arguments.iter().any(Self::changes_or_calls))
    }

    fn changes_or_calls(argument: &TypedArgument) -> bool {
        argument.borrow == Borrow::Mutable
            || matches!(argument.value.ty, Type::Function(..) | Type::Mut(..))
    }

    pub fn follow<'w>(
        &mut self,
        callee: &'w TypedExpr,
        bound: &ClosuresByName<'w>,
    ) -> CalledClosures<'w> {
        if Self::names_a_function(callee) {
            return CalledClosures::Function;
        }
        let closures = bound.closures_of(callee).unwrap_or_default();
        self.followed += closures.len();
        if closures.is_empty() {
            CalledClosures::Unknown
        } else if self.followed > Self::MOST_FOLLOWED {
            CalledClosures::PastTheLimit
        } else {
            CalledClosures::Known(closures)
        }
    }

    pub fn lose_the_item(&mut self) {
        self.lost = true;
    }

    fn names_a_function(callee: &TypedExpr) -> bool {
        matches!(&callee.kind, TypedExprKind::Leaf(leaf) if !matches!(leaf, TypedLeaf::Local(_)))
    }
}

#[cfg(test)]
mod tests {
    use super::FollowedCalls;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::called_closures::CalledClosures;
    use crate::ownership::loans::closures_by_name::ClosuresByName;
    use crate::types::{TypedExpr, TypedExprKind};

    struct CallsFixture {
        source: LambdaSource,
    }

    impl CallsFixture {
        fn new() -> Self {
            Self {
                source: LambdaSource::new(
                    "(defn apply-to (f x) (f x))\n\n(defn main ()\n  (local n 1)\n  (local v (vec 1))\n  (local lent (mut v))\n  (local assigned (set! n 2))\n  (local changed (push! lent 2))\n  (local read (fn (x) (+ x 1)))\n  (local called (read n))\n  (local passed (apply-to read n))\n  (println n called passed))",
                ),
            }
        }

        fn may_lose_the_item_after(&self, local: &str) -> bool {
            let mut calls = FollowedCalls::default();
            calls.note(self.source.bound(local));
            calls.may_lose_the_item()
        }

        fn callee_of(&self, local: &str) -> &TypedExpr {
            match &self.source.bound(local).kind {
                TypedExprKind::Call(callee, _) => callee,
                _ => unreachable!("`{local}` is bound to a call"),
            }
        }
    }

    #[test]
    fn a_callback_that_assigns_may_lose_its_item() {
        assert!(CallsFixture::new().may_lose_the_item_after("assigned"));
    }

    #[test]
    fn a_callback_that_passes_a_mutable_borrow_on_may_lose_its_item() {
        assert!(CallsFixture::new().may_lose_the_item_after("changed"));
    }

    #[test]
    fn a_callback_that_passes_a_closure_on_may_lose_its_item() {
        assert!(CallsFixture::new().may_lose_the_item_after("passed"));
    }

    #[test]
    fn a_callback_that_calls_a_closure_with_a_number_keeps_its_item() {
        assert!(!CallsFixture::new().may_lose_the_item_after("called"));
    }

    #[test]
    fn a_call_names_a_function_or_a_closure_that_the_walk_may_not_know() {
        let fixture = CallsFixture::new();
        let bound = ClosuresByName::default();
        let mut calls = FollowedCalls::default();
        let mut follow = |callee| calls.follow(callee, &bound);
        assert!(matches!(
            follow(fixture.callee_of("passed")),
            CalledClosures::Function
        ));
        assert!(matches!(
            follow(fixture.callee_of("called")),
            CalledClosures::Unknown
        ));
    }

    #[test]
    fn a_callback_loses_its_item_when_told() {
        let mut calls = FollowedCalls::default();
        assert!(!calls.may_lose_the_item());
        calls.lose_the_item();
        assert!(calls.may_lose_the_item());
    }

    #[test]
    fn the_walk_follows_no_more_closures_than_the_limit() {
        let fixture = CallsFixture::new();
        let mut bound = ClosuresByName::default();
        let read = fixture.source.binder("read").binding;
        bound.bind(read, fixture.source.bound("read"));
        let mut calls = FollowedCalls::default();
        for _ in 0..FollowedCalls::MOST_FOLLOWED {
            assert!(matches!(
                calls.follow(fixture.callee_of("called"), &bound),
                CalledClosures::Known(closures) if closures.len() == 1
            ));
        }
        assert!(matches!(
            calls.follow(fixture.callee_of("called"), &bound),
            CalledClosures::PastTheLimit
        ));
    }
}
