use super::held_types::HeldTypes;
use super::kind_map::KindMap;

#[derive(Clone, Copy)]
pub(super) struct KindMaps<'a> {
    pub(super) parameters: &'a KindMap,
    pub(super) bindings: &'a KindMap,
    pub(super) held: &'a HeldTypes,
    pub(super) results: &'a HeldTypes,
}
