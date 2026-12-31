use super::written_refusal::PassedCause;
use crate::core::BindingId;
use crate::types::ty::GenericId;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::types) struct RefusedRead {
    pub(in crate::types) function: BindingId,
    pub(in crate::types) owner: GenericId,
    pub(in crate::types) field_trait: BindingId,
    pub(in crate::types) cause: PassedCause,
}
