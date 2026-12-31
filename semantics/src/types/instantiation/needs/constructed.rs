use crate::core::BindingId;
use crate::types::ty::Type;

pub(in crate::types::instantiation) struct Constructed<'e> {
    pub(in crate::types::instantiation) binding: BindingId,
    pub(in crate::types::instantiation) checked: &'e Type,
}
