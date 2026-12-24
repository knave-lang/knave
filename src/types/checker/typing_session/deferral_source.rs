use super::TypingSession;
use crate::types::deferred_decisions::DeferredDecisions;
use crate::types::fields::OpenFieldReads;
use crate::types::open_collections::OpenCollections;
use crate::types::passing::{ArgumentPassing, PassingBorrows, PassingTables};
use crate::types::reopened_positions::ReopenedPositions;
use crate::types::sources::DeferralSource;
use crate::types::try_conversion::TryConversion;

impl DeferralSource for TypingSession<'_> {
    fn deferred(&self) -> &DeferredDecisions {
        self.deferred
    }

    fn deferred_mut(&mut self) -> &mut DeferredDecisions {
        self.deferred
    }

    fn passing_borrows(&mut self) -> PassingBorrows<'_> {
        let tables = PassingTables {
            declarations: self.declarations,
            bindings: self.bindings,
            generics: self.generics.params(),
            collected: self.collected,
            enclosing: self.scope.innermost_span(),
        };
        PassingBorrows {
            tables,
            unifier: self.unifier,
            deferred: self.deferred,
            locals: self.scope.locals_mut(),
        }
    }

    fn argument_passing(&mut self) -> ArgumentPassing<'_> {
        let borrows = self.passing_borrows();
        ArgumentPassing::new(borrows.tables, borrows.unifier, borrows.deferred)
    }

    fn reopened_positions(&mut self) -> ReopenedPositions<'_> {
        let borrows = self.passing_borrows();
        ReopenedPositions::new(borrows.tables, borrows.unifier, borrows.deferred)
    }

    fn open_collections(&mut self) -> OpenCollections<'_> {
        let borrows = self.passing_borrows();
        OpenCollections::new(borrows.tables, borrows.unifier, borrows.deferred)
    }

    fn try_conversion(&mut self) -> TryConversion<'_> {
        let borrows = self.passing_borrows();
        TryConversion::new(borrows.tables, borrows.unifier, borrows.deferred)
    }

    fn open_reads_beside_declarations(&mut self) -> OpenFieldReads<'_> {
        let reads = self.deferred.open_annotations.reads_mut();
        OpenFieldReads::new(self.unifier, reads, self.declarations)
    }
}
