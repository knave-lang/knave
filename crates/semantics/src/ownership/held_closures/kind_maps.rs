use super::bound_kinds::BoundKinds;
use super::held_types::HeldTypes;
use super::parameter_kinds::ParameterKinds;

#[derive(Clone, Copy)]
pub(in crate::ownership) struct KindMaps<'a> {
    pub(in crate::ownership) parameters: &'a ParameterKinds,
    pub(in crate::ownership) bindings: &'a BoundKinds,
    pub(in crate::ownership) held: &'a HeldTypes,
    pub(in crate::ownership) results: &'a HeldTypes,
}
