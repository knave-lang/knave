use super::TypingSession;
use crate::types::access::ScopeAccess;
use crate::types::body::BodyScope;

impl ScopeAccess for TypingSession<'_> {
    fn scope(&self) -> &BodyScope {
        &self.scope
    }

    fn scope_mut(&mut self) -> &mut BodyScope {
        &mut self.scope
    }
}
