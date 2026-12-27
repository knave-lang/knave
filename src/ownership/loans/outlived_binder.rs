use crate::core::BindingId;
use crate::types::{TypedBinder, TypedBlock};

pub struct OutlivedBinder<'w> {
    binder: &'w TypedBinder,
    body: &'w TypedBlock,
}

impl<'w> OutlivedBinder<'w> {
    pub fn new(binder: &'w TypedBinder, body: &'w TypedBlock) -> Self {
        Self { binder, body }
    }

    pub fn binding(&self) -> BindingId {
        self.binder.binding
    }

    pub fn binder(&self) -> &'w TypedBinder {
        self.binder
    }

    pub fn body(&self) -> &'w TypedBlock {
        self.body
    }
}
