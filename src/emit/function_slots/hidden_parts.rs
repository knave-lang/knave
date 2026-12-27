use super::slot_type::SlotType;
use crate::types::GenericId;

pub(super) struct HiddenParts {
    pub(super) parameters: Vec<usize>,
    pub(super) result: SlotType,
    pub(super) written_generics: Vec<GenericId>,
}

impl Default for HiddenParts {
    fn default() -> Self {
        Self {
            parameters: Vec::new(),
            result: SlotType::Captured,
            written_generics: Vec::new(),
        }
    }
}
