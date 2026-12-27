use super::binding_closures::BindingClosures;
use super::held_types::HeldTypes;
use super::kind_map::KindMap;

#[derive(Clone, Copy)]
pub(in crate::ownership) struct FoundClosures<'k> {
    pub(in crate::ownership) parameters: &'k KindMap,
    pub(in crate::ownership) bindings: &'k BindingClosures,
    pub(in crate::ownership) results: &'k HeldTypes,
}
