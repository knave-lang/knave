use crate::core::{BinderOrigin, BindingArena, BindingId};
use crate::expand::{MacroCallLookup, Program};
use crate::source::Span;

#[derive(Clone, Copy)]
pub struct BinderOrigins<'p> {
    arena: &'p BindingArena,
    calls: &'p dyn MacroCallLookup,
}

impl<'p> BinderOrigins<'p> {
    pub fn new(arena: &'p BindingArena, calls: &'p dyn MacroCallLookup) -> Self {
        Self { arena, calls }
    }

    pub fn of(program: &'p Program) -> Self {
        Self::new(&program.bindings, program.macro_calls.origins.as_ref())
    }

    pub fn origin(self, binding: BindingId, place: Span) -> BinderOrigin {
        let recorded = self.arena.origins().of(binding);
        if recorded == BinderOrigin::Written && self.calls.is_macro_call(place) {
            BinderOrigin::Introduced
        } else {
            recorded
        }
    }
}
