use rustc_hash::{FxHashMap, FxHashSet};

use super::carried_closures::CarriedClosures;
use super::kind_map::KindMap;
use super::pass_graph::PassGraph;
use crate::core::BindingId;
use crate::types::ClosureKind;

pub(super) struct RequiredKinds {
    kinds: FxHashMap<BindingId, ClosureKind>,
    kept: FxHashSet<BindingId>,
}

impl RequiredKinds {
    pub(super) fn starting_from(
        written: FxHashMap<BindingId, ClosureKind>,
        carried: &CarriedClosures,
    ) -> Self {
        let mut required = Self {
            kinds: written,
            kept: FxHashSet::default(),
        };
        for parameter in carried.parameters() {
            required.require(parameter, ClosureKind::FnOnce);
            required.keep(parameter);
        }
        required
    }

    pub(super) fn require(&mut self, parameter: BindingId, kind: ClosureKind) {
        let required = self.kinds.entry(parameter).or_insert(ClosureKind::Fn);
        *required = (*required).max(kind);
    }

    pub(super) fn keep(&mut self, parameter: BindingId) {
        self.kept.insert(parameter);
    }

    pub(super) fn sharing_cycles(mut self, passes: &PassGraph) -> Self {
        passes.share_cycle_kinds(&mut self.kinds);
        passes.share_kept(&mut self.kept);
        self
    }

    pub(super) fn limits(&self) -> KindMap {
        let limits = (self.kept.iter())
            .filter_map(|parameter| Some((*parameter, *self.kinds.get(parameter)?)));
        KindMap::from(limits.collect::<FxHashMap<_, _>>())
    }

    pub(super) fn raised_to(mut self, passed: &KindMap) -> FxHashMap<BindingId, ClosureKind> {
        for parameter in &self.kept {
            if let Some(limit) = self.kinds.get_mut(parameter) {
                *limit = (*limit).min(passed.kind(*parameter));
            }
        }
        self.kinds
    }
}
