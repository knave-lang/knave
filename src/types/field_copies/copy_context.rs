use std::rc::Rc;

use super::copied_bindings::CopiedBindings;
use super::copied_calls::CopiedCalls;
use super::copy_family::CopyFamily;
use super::copy_plan::CopyPlan;

#[derive(Default)]
pub(in crate::types) struct CopyContext {
    pub(in crate::types) calls: CopiedCalls,
    pub(in crate::types) copied: CopiedBindings,
    pub(super) families: Vec<CopyFamily>,
}

impl CopyContext {
    pub(in crate::types) fn new(plan: Rc<CopyPlan>) -> Self {
        Self {
            calls: CopiedCalls::new(plan),
            ..Self::default()
        }
    }
}
