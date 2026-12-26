use crate::core::BindingId;
use crate::types::Type;

#[derive(Clone, Copy)]
pub enum StoreTarget<'e> {
    Local(BindingId, &'e Type),
    Through(BindingId),
    Elsewhere,
}
