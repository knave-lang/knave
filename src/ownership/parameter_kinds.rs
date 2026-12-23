use super::kind_map::KindMap;

#[derive(Clone, Default)]
pub(super) struct ParameterKinds {
    pub(super) kinds: KindMap,
    pub(super) kept_limits: KindMap,
}

impl ParameterKinds {
    pub(super) fn agree_with(&self, other: &Self) -> bool {
        self.kinds.agrees_with(&other.kinds) && self.kept_limits == other.kept_limits
    }
}
