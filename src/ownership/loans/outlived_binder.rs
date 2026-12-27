use crate::core::BindingId;
use crate::types::{TypedArm, TypedBinder, TypedBlock, TypedMatch};

pub struct OutlivedBinder<'w> {
    binder: &'w TypedBinder,
    arm: &'w TypedArm,
    matched: &'w TypedMatch,
}

impl<'w> OutlivedBinder<'w> {
    pub fn new(binder: &'w TypedBinder, arm: &'w TypedArm, matched: &'w TypedMatch) -> Self {
        Self {
            binder,
            arm,
            matched,
        }
    }

    pub fn binding(&self) -> BindingId {
        self.binder.binding
    }

    pub fn binder(&self) -> &'w TypedBinder {
        self.binder
    }

    pub fn body(&self) -> &'w TypedBlock {
        &self.arm.body
    }

    pub fn matched(&self) -> &'w TypedMatch {
        self.matched
    }
}
