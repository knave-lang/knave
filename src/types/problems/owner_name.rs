use crate::core::{BindingArena, BindingId};
use crate::types::display::NameDisplay;

pub struct OwnerName {
    pub shown: String,
    pub written: String,
}

impl OwnerName {
    pub fn of(bindings: &BindingArena, owner: BindingId) -> Self {
        Self {
            shown: NameDisplay::new(bindings).show(owner),
            written: bindings.get(owner).name().to_string(),
        }
    }

    pub fn unqualified(name: &str) -> Self {
        Self {
            shown: name.to_string(),
            written: name.to_string(),
        }
    }
}
