use crate::core::BindingId;

#[derive(Clone, Debug, Default)]
pub struct CapturesOfResults {
    pub all: Vec<BindingId>,
    pub copied: Vec<BindingId>,
}

impl CapturesOfResults {
    pub const NONE: Self = Self {
        all: Vec::new(),
        copied: Vec::new(),
    };
}
