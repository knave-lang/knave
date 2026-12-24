use super::TypingSession;
use crate::types::declarations::Declarations;
use crate::types::prelude_types::PreludeTypes;
use crate::types::sources::DeclarationSource;

impl DeclarationSource for TypingSession<'_> {
    fn declarations(&self) -> &Declarations {
        self.declarations
    }

    fn prelude_types(&self) -> PreludeTypes<'_> {
        PreludeTypes::new(&self.declarations.types().rust_types)
    }
}
