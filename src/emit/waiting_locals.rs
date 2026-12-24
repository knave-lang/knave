use rustc_hash::{FxHashMap, FxHashSet};

use super::instantiation_progress::Instantiation;
use crate::core::BindingId;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Default)]
pub(super) struct WaitingLocals {
    instantiations: FxHashMap<BindingId, Vec<Instantiation>>,
    derived: FxHashSet<BindingId>,
}

impl WaitingLocals {
    pub(super) fn wait(&mut self, local: BindingId, instantiation: Instantiation) {
        self.instantiations
            .entry(local)
            .or_default()
            .push(instantiation);
    }

    pub(super) fn instantiations_of(&self, local: BindingId) -> Vec<Instantiation> {
        self.instantiations.get(&local).cloned().unwrap_or_default()
    }

    pub(super) fn derive(&mut self, local: BindingId) {
        self.derived.insert(local);
    }

    pub(super) fn is_derived(&self, local: BindingId) -> bool {
        self.derived.contains(&local)
    }

    pub(super) fn is_waiting(&self, local: BindingId) -> bool {
        self.instantiations.contains_key(&local)
    }

    pub(super) fn are_mentioned_in(&self, value: &TypedExpr) -> bool {
        if self.instantiations.is_empty() {
            return false;
        }
        match value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => {
                self.is_waiting(local) || self.is_derived(local)
            }
            _ => (value.children().into_iter()).any(|child| self.are_mentioned_in(child)),
        }
    }

    pub(super) fn are_out_of_reach_of(&self, holder: BindingId, value: &TypedExpr) -> bool {
        match value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => {
                self.is_derived(local) || !self.shares_every_instantiation(holder, local)
            }
            _ => {
                (value.children().into_iter()).any(|child| self.are_out_of_reach_of(holder, child))
            }
        }
    }

    fn shares_every_instantiation(&self, holder: BindingId, local: BindingId) -> bool {
        let held = self.instantiations_of(holder);
        (self.instantiations_of(local).iter())
            .all(|waiting| held.iter().any(|each| each.span == waiting.span))
    }
}
