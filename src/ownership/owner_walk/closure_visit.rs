use std::ops::ControlFlow;

use super::call_scope::ScopedClosure;
use super::walk_memory::WalkMemory;

pub(super) struct ClosureVisit<'v, 'p> {
    pub(super) memory: &'v WalkMemory<'p>,
    pub(super) on_closure: &'v mut dyn FnMut(ScopedClosure<'p>) -> ControlFlow<()>,
}
