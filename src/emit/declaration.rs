use crate::core::BindingId;
use crate::types::TypedBinder;

pub enum Declaration {
    Temporary(String),
    Local(TypedBinder),
    KeptBinder(TypedBinder),
}

impl Declaration {
    pub fn local(&self) -> Option<BindingId> {
        match self {
            Self::Temporary(_) => None,
            Self::Local(binder) | Self::KeptBinder(binder) => Some(binder.binding),
        }
    }
}
