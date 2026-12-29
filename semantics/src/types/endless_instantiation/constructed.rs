use crate::core::BindingId;
use crate::types::ty::Type;

pub(super) struct Constructed<'e> {
    pub(super) binding: BindingId,
    pub(super) checked: &'e Type,
}
