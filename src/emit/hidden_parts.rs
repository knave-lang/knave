use super::slot_type::SlotType;

pub(super) struct HiddenParts {
    pub(super) parameters: Vec<usize>,
    pub(super) result: SlotType,
}

impl Default for HiddenParts {
    fn default() -> Self {
        Self {
            parameters: Vec::new(),
            result: SlotType::Captured,
        }
    }
}
