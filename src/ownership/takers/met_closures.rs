use rustc_hash::FxHashSet;

use super::closure_takers::ClosureTakers;
use super::taker_walk::TakerWalk;
use crate::core::BindingId;
use crate::types::TypedLambda;

pub(in crate::ownership) struct MetClosures<'w> {
    walk: &'w TakerWalk<'w>,
    closures: FxHashSet<BindingId>,
}

impl<'w> MetClosures<'w> {
    pub(in crate::ownership) fn on(walk: &'w TakerWalk<'w>) -> Self {
        Self {
            walk,
            closures: FxHashSet::default(),
        }
    }

    pub(in crate::ownership) fn add_settled_parameters(
        &mut self,
        lambda: &TypedLambda,
    ) -> Vec<BindingId> {
        if !self.walk.settles(lambda) {
            return Vec::new();
        }
        let parameters: Vec<BindingId> = ClosureTakers::closures_taken_by(lambda).collect();
        self.closures.extend(&parameters);
        parameters
    }

    pub(in crate::ownership) fn add(&mut self, closure: BindingId) {
        self.closures.insert(closure);
    }

    pub(in crate::ownership) fn contains(&self, binding: BindingId) -> bool {
        self.closures.contains(&binding)
    }
}
