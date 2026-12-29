use rustc_hash::{FxHashMap, FxHashSet};

use super::carried_closures::CarriedClosures;
use super::held_closures::{KindMap, ParameterKinds};
use super::pass_graph::PassGraph;
use super::takers::SettledKind;
use crate::core::BindingId;
use crate::types::ClosureKind;

#[derive(PartialEq)]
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

    pub(super) fn require_settled(&mut self, settled: FxHashMap<BindingId, SettledKind>) {
        for (parameter, settled) in settled {
            self.require(parameter, settled.kind());
            if settled.is_kept() {
                self.keep(parameter);
            }
        }
    }

    fn require(&mut self, parameter: BindingId, kind: ClosureKind) {
        let required = self.kinds.entry(parameter).or_insert(ClosureKind::Fn);
        *required = (*required).max(kind);
    }

    fn keep(&mut self, parameter: BindingId) {
        self.kept.insert(parameter);
    }

    pub(super) fn sharing_cycles(mut self, passes: &PassGraph) -> Self {
        passes.share_cycle_kinds(&mut self.kinds);
        self
    }

    pub(super) fn widest(
        mut self,
        parameters: impl Iterator<Item = BindingId>,
        known: &ParameterKinds,
    ) -> Self {
        for parameter in parameters {
            self.kinds.entry(parameter).or_insert(ClosureKind::FnOnce);
            if known.kept_limit(parameter).is_some() {
                self.keep(parameter);
            }
        }
        self
    }

    pub(super) fn limits(&self) -> KindMap {
        let limits = (self.kept.iter())
            .filter_map(|parameter| Some((*parameter, *self.kinds.get(parameter)?)));
        KindMap::from(limits.collect::<FxHashMap<_, _>>())
    }

    pub(super) fn raised_to(&self, passed: &KindMap, widest: &ParameterKinds) -> KindMap {
        let raised = self.kinds.iter().map(|(parameter, required)| {
            let passed = passed.kind(*parameter);
            let followed = passed.min(widest.limit(*parameter));
            let least = if self.kept.contains(parameter) {
                passed.min(*required)
            } else {
                *required
            };
            (*parameter, least.max(followed))
        });
        KindMap::from(raised.collect::<FxHashMap<_, _>>())
    }
}
