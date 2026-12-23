use super::bound_kinds::BoundKinds;
use super::held_types::HeldTypes;
use super::parameter_kinds::ParameterKinds;

#[derive(Clone, Copy)]
pub(super) struct KindMaps<'a> {
    pub(super) parameters: &'a ParameterKinds,
    pub(super) bindings: &'a BoundKinds,
    pub(super) held: &'a HeldTypes,
    pub(super) results: &'a HeldTypes,
}
