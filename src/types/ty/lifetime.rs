use std::hash::{Hash, Hasher};

use crate::core::BindingId;

#[derive(Clone, Copy, Debug)]
pub enum Lifetime {
    Elided,
    LentByCall,
    Written(BindingId),
}

impl Lifetime {
    pub fn written(binding: BindingId) -> Self {
        Self::Written(binding)
    }

    pub fn is_elided(self) -> bool {
        self.binding().is_none()
    }

    fn binding(self) -> Option<BindingId> {
        match self {
            Self::Written(binding) => Some(binding),
            Self::Elided | Self::LentByCall => None,
        }
    }
}

impl PartialEq for Lifetime {
    fn eq(&self, other: &Self) -> bool {
        self.binding() == other.binding()
    }
}

impl Eq for Lifetime {}

impl Hash for Lifetime {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.binding().hash(state);
    }
}
