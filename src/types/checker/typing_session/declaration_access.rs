use super::TypingSession;
use crate::types::access::DeclarationAccess;
use crate::types::declarations::Declarations;
use crate::types::prelude_types::PreludeTypes;

impl DeclarationAccess for TypingSession<'_> {
    fn declarations(&self) -> &Declarations {
        self.declarations
    }

    fn prelude_types(&self) -> PreludeTypes<'_> {
        PreludeTypes::new(&self.declarations.types().rust_types)
    }
}
