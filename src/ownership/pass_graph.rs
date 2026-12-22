use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::types::ClosureKind;

#[derive(Default)]
pub(super) struct PassGraph {
    targets: FxHashMap<BindingId, FxHashSet<BindingId>>,
    cycle_peers: FxHashMap<BindingId, Vec<BindingId>>,
}

impl PassGraph {
    pub(super) fn record(&mut self, passed: BindingId, target: BindingId) {
        self.targets.entry(passed).or_default().insert(target);
    }

    pub(super) fn find_cycle_peers(&mut self, has_inferred_kind: impl Fn(BindingId) -> bool) {
        let parameters: Vec<BindingId> = self.targets.keys().copied().collect();
        for parameter in &parameters {
            let peers: Vec<BindingId> = (parameters.iter().copied())
                .filter(|other| {
                    self.reaches(*parameter, *other) && self.reaches(*other, *parameter)
                })
                .collect();
            if !peers.is_empty() && has_inferred_kind(*parameter) {
                self.cycle_peers.insert(*parameter, peers);
            }
        }
    }

    pub(super) fn share_cycle_kinds(&self, kinds: &mut FxHashMap<BindingId, ClosureKind>) {
        for (parameter, peers) in &self.cycle_peers {
            let shared = peers
                .iter()
                .filter_map(|peer| kinds.get(peer))
                .copied()
                .fold(ClosureKind::FnOnce, ClosureKind::min);
            if let Some(kind) = kinds.get_mut(parameter) {
                *kind = (*kind).min(shared);
            }
        }
    }

    pub(super) fn reaches(&self, from: BindingId, parameter: BindingId) -> bool {
        let Some(targets) = self.targets.get(&from) else {
            return false;
        };
        let mut pending: Vec<BindingId> = targets.iter().copied().collect();
        let mut visited = FxHashSet::default();
        while let Some(current) = pending.pop() {
            if current == parameter {
                return true;
            }
            if !visited.insert(current) {
                continue;
            }
            if let Some(targets) = self.targets.get(&current) {
                pending.extend(targets);
            }
        }
        false
    }
}
