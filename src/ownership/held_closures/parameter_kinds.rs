use super::kind_map::KindMap;

#[derive(Clone, Default)]
pub(in crate::ownership) struct ParameterKinds {
    pub(in crate::ownership) kinds: KindMap,
    pub(in crate::ownership) kept_limits: KindMap,
}

impl ParameterKinds {
    pub(in crate::ownership) fn agree_with(&self, other: &Self) -> bool {
        self.kinds.agrees_with(&other.kinds) && self.kept_limits == other.kept_limits
    }
}
