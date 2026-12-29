use rustc_hash::FxHashMap;

use super::kind_map::KindMap;
use crate::core::BindingId;
use crate::types::ClosureKind;

#[derive(Clone, Default)]
pub(in crate::ownership) struct ParameterKinds {
    kinds: KindMap,
    kept_limits: KindMap,
}

impl ParameterKinds {
    pub(in crate::ownership) fn kinds(&self) -> &KindMap {
        &self.kinds
    }

    pub(in crate::ownership) fn kept_limit(&self, parameter: BindingId) -> Option<ClosureKind> {
        self.kept_limits.get(parameter)
    }

    pub(in crate::ownership) fn limit(&self, parameter: BindingId) -> ClosureKind {
        (self.kept_limit(parameter)).unwrap_or_else(|| self.kinds.kind(parameter))
    }

    pub(in crate::ownership) fn has_kept_limits(&self, limits: &KindMap) -> bool {
        self.kept_limits == *limits
    }

    pub(in crate::ownership) fn replace_kinds(&mut self, kinds: KindMap) {
        self.kinds = kinds;
    }

    pub(in crate::ownership) fn replace_kept_limits(&mut self, limits: KindMap) {
        self.kept_limits = limits;
    }

    pub(in crate::ownership) fn agree_with(&self, other: &Self) -> bool {
        self.kinds.agrees_with(&other.kinds) && self.has_kept_limits(&other.kept_limits)
    }
}

impl From<FxHashMap<BindingId, ClosureKind>> for ParameterKinds {
    fn from(written: FxHashMap<BindingId, ClosureKind>) -> Self {
        Self {
            kinds: KindMap::from(written),
            kept_limits: KindMap::default(),
        }
    }
}
