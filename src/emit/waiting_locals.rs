use rustc_hash::FxHashMap;

use super::computed_sources::ComputedSources;
use super::instantiation::Instantiation;
use crate::core::BindingId;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Default)]
pub(super) struct WaitingLocals {
    instantiations: FxHashMap<BindingId, Vec<Instantiation>>,
    sources: FxHashMap<BindingId, ComputedSources>,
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

    pub(super) fn derive(&mut self, local: BindingId, sources: ComputedSources) {
        self.sources.insert(local, sources);
    }

    pub(super) fn sources_of(&self, local: BindingId) -> Option<&ComputedSources> {
        self.sources.get(&local)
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
                self.is_waiting(local) || self.sources.contains_key(&local)
            }
            _ => (value.children().into_iter()).any(|child| self.are_mentioned_in(child)),
        }
    }

    pub(super) fn are_out_of_reach_of(&self, holder: BindingId, value: &TypedExpr) -> bool {
        match value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => {
                self.sources.contains_key(&local) || !self.shares_every_instantiation(holder, local)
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
