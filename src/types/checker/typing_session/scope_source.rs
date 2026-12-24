use super::TypingSession;
use crate::types::body_scope::BodyScope;
use crate::types::sources::ScopeSource;

impl ScopeSource for TypingSession<'_> {
    fn scope(&self) -> &BodyScope {
        &self.scope
    }

    fn scope_mut(&mut self) -> &mut BodyScope {
        &mut self.scope
    }
}
