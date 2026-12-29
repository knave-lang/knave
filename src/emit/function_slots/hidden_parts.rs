use super::slot_type::SlotType;
use crate::types::GenericId;

pub(super) struct HiddenParts {
    pub(super) parameters: Vec<usize>,
    pub(super) result: SlotType,
    pub(super) held_in_parameters: SlotType,
    pub(super) written_generics: Vec<GenericId>,
}

impl HiddenParts {
    pub(super) fn read_by_rust() -> Self {
        Self {
            held_in_parameters: SlotType::ReadByRust,
            ..Self::default()
        }
    }
}

impl Default for HiddenParts {
    fn default() -> Self {
        Self {
            parameters: Vec::new(),
            result: SlotType::Captured,
            held_in_parameters: SlotType::Pointer,
            written_generics: Vec::new(),
        }
    }
}
