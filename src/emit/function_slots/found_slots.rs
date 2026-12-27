use super::slot_arena::SlotArena;
use crate::core::BindingId;
use crate::types::Type;

#[derive(Default)]
pub(in crate::emit) struct FoundSlots {
    pub(in crate::emit) slots: SlotArena,
    pub(super) written_lets: Vec<(BindingId, Type)>,
}
