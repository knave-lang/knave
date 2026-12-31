use crate::core::Namespace;
use crate::reader::Symbol;
use crate::scope::{LargestCandidates, Phase, VisibleNames};

pub(super) struct ComparedNames<'t> {
    lookups: [[LargestCandidates<'t>; 2]; 2],
}

impl<'t> ComparedNames<'t> {
    pub(super) fn of(names: VisibleNames<'t>, left: &Symbol, right: &Symbol) -> Self {
        let lookups = [Namespace::Value, Namespace::Type].map(|namespace| {
            [left, right].map(|symbol| names.largest_candidates(symbol, namespace, Phase::Runtime))
        });
        Self { lookups }
    }

    pub(super) fn mark_pair_bound_together(&self) -> bool {
        let Some(pair) = self.lookups.iter().find(|[left, right]| {
            let left_binding = left.bound();
            left_binding.is_some() && left_binding == right.bound()
        }) else {
            return false;
        };
        pair.iter().for_each(LargestCandidates::mark_bound_winner);
        true
    }

    pub(super) fn mark_bound_sides_of_equal_names(&self) -> bool {
        let sides = self.lookups.iter().flatten();
        let unbound_everywhere = sides.clone().all(LargestCandidates::is_unbound);
        sides.for_each(LargestCandidates::mark_bound_winner);
        unbound_everywhere
    }
}
