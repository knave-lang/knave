use crate::core::BindingId;
use crate::types::HiddenValues;

#[derive(Clone, Copy)]
pub struct DroppedValue {
    binding: BindingId,
    hidden: HiddenValues,
}

impl DroppedValue {
    pub fn new(binding: BindingId, hidden: HiddenValues) -> Self {
        Self { binding, hidden }
    }

    pub fn binding(&self) -> BindingId {
        self.binding
    }

    pub fn hidden(&self) -> HiddenValues {
        self.hidden
    }
}
