use super::slot_type::SlotType;
use crate::core::BindingId;

pub(super) struct CalleeHold {
    pub(super) hidden_params: Vec<usize>,
    pub(super) pointer_params: Vec<usize>,
    pub(super) pointer_of: Option<BindingId>,
    pub(super) result: SlotType,
}

impl CalleeHold {
    pub(super) fn hiding(hidden_params: Vec<usize>) -> Self {
        Self {
            hidden_params,
            pointer_params: Vec::new(),
            pointer_of: None,
            result: SlotType::Captured,
        }
    }
}
