use rustc_hash::FxHashSet;

use super::binder_sources::BinderSources;
use super::called_closures::CalledClosures;
use super::double_borrows::DoubleBorrows;
use super::held_lends::HeldLends;
use super::lend_flows::LendFlows;
use super::lent_roots::LentRoots;
use crate::core::BindingId;
use crate::types::{TypedExpr, TypedLambda};

pub(super) struct StrandedCalls<'c, 'p> {
    pub(super) roots: &'c LentRoots<'c, 'p>,
    pub(super) flows: &'c LendFlows<'c, 'p>,
    pub(super) named: &'c FxHashSet<BindingId>,
}

impl<'p> StrandedCalls<'_, 'p> {
    pub(super) fn of(&self, function: &'p TypedLambda, tail: &'p TypedExpr) -> HeldLends<'p> {
        let sources: &BinderSources<'p> = self.roots.sources();
        let closures = CalledClosures::within(function, sources);
        (closures.reached_from(tail).into_iter())
            .filter(|closure| {
                DoubleBorrows::are_in(&tail.ty) || !self.are_lent_by_the_named(&closure.arguments)
            })
            .filter_map(|closure| closure.lambda.body.tail())
            .map(|made| self.flows.held_by(made))
            .fold(HeldLends::default(), HeldLends::merged)
    }

    fn are_lent_by_the_named(&self, arguments: &[&'p TypedExpr]) -> bool {
        (arguments.iter())
            .flat_map(|argument| self.roots.owners_of(argument))
            .all(|owner| self.named.contains(&owner))
    }
}
