use crate::core::BindingId;
use crate::types::{TypedBinder, TypedMatch};

pub struct OutlivedBinder<'w> {
    binder: &'w TypedBinder,
    matched: &'w TypedMatch,
}

impl<'w> OutlivedBinder<'w> {
    pub fn new(binder: &'w TypedBinder, matched: &'w TypedMatch) -> Self {
        Self { binder, matched }
    }

    pub fn binding(&self) -> BindingId {
        self.binder.binding
    }

    pub fn binder(&self) -> &'w TypedBinder {
        self.binder
    }

    pub fn matched(&self) -> &'w TypedMatch {
        self.matched
    }
}
