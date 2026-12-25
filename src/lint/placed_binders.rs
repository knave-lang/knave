use crate::core::{BinderOrigin, BindingArena, BindingId};
use crate::expand::{MacroCallLookup, Program};
use crate::source::Span;

#[derive(Clone, Copy)]
pub struct PlacedBinders<'p> {
    arena: &'p BindingArena,
    calls: &'p dyn MacroCallLookup,
}

impl<'p> PlacedBinders<'p> {
    pub fn new(arena: &'p BindingArena, calls: &'p dyn MacroCallLookup) -> Self {
        Self { arena, calls }
    }

    pub fn of(program: &'p Program) -> Self {
        Self::new(&program.bindings, program.call_origins.as_ref())
    }

    pub fn arena(self) -> &'p BindingArena {
        self.arena
    }

    pub fn origin(self, binding: BindingId, place: Span) -> BinderOrigin {
        let recorded = self.arena.origin(binding);
        if recorded == BinderOrigin::Written && self.is_macro_call(place) {
            BinderOrigin::Introduced
        } else {
            recorded
        }
    }

    fn is_macro_call(self, place: Span) -> bool {
        self.calls.introducing_macro(place).is_some()
    }
}
