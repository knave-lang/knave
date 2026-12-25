use super::TypingSession;
use crate::core::BindingArena;
use crate::types::access::BindingAccess;

impl BindingAccess for TypingSession<'_> {
    fn bindings(&self) -> &BindingArena {
        self.bindings
    }

    fn bindings_mut(&mut self) -> &mut BindingArena {
        self.bindings
    }
}
