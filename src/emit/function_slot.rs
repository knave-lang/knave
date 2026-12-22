use super::slot_entry::SlotEntry;
use super::written_value::WrittenValue;
use crate::core::BindingId;
use crate::types::{Type, TypeVar};

#[derive(Default)]
pub(super) struct FunctionSlot {
    pub(super) entries: Vec<SlotEntry>,
    pub(super) empty_lets: Vec<BindingId>,
    pub(super) written_at: Option<WrittenValue>,
    pub(super) takes_any: bool,
    pub(super) signature: Option<Type>,
    pub(super) origin: Option<Vec<Type>>,
    pub(super) pointer_of: Vec<BindingId>,
    pub(super) holder: Option<TypeVar>,
    pub(super) joined: Option<TypeVar>,
}
