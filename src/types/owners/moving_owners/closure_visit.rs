use std::ops::ControlFlow;

use super::call_scope::ScopedClosure;
use super::visited_calls::VisitedCalls;

pub(super) struct ClosureVisit<'v, 'p> {
    pub(super) visited: &'v VisitedCalls<'p>,
    pub(super) on_closure: &'v mut dyn FnMut(ScopedClosure<'p>) -> ControlFlow<()>,
}
