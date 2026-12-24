use super::TypingSession;
use crate::core::BindingArena;
use crate::types::sources::BindingSource;

impl BindingSource for TypingSession<'_> {
    fn bindings(&self) -> &BindingArena {
        self.bindings
    }

    fn bindings_mut(&mut self) -> &mut BindingArena {
        self.bindings
    }
}
