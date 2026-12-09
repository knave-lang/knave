use super::ty::GenericId;
use super::written_refusal::WrittenRefusal;
use crate::core::BindingId;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct RefusedRead {
    pub(super) function: BindingId,
    pub(super) owner: GenericId,
    pub(super) field_trait: BindingId,
    pub(super) refusal: WrittenRefusal,
}
