use super::TypingSession;
use crate::types::entry_success::EntrySuccess;
use crate::types::passing::PassingBorrows;
use crate::types::sources::{DeferralSource, SubstitutionSource};
use crate::types::unification::Unification;
use crate::types::unifier::Unifier;
use crate::types::variable_linking::VariableLinking;
use crate::types::variant_candidates::VariantCandidates;

impl SubstitutionSource for TypingSession<'_> {
    fn unifier(&self) -> &Unifier {
        self.unifier
    }

    fn unifier_mut(&mut self) -> &mut Unifier {
        self.unifier
    }

    fn unification(&mut self) -> Unification<'_> {
        let PassingBorrows {
            tables, unifier, ..
        } = self.passing_borrows();
        tables.unification(unifier)
    }

    fn variant_candidates(&mut self) -> VariantCandidates<'_> {
        let PassingBorrows {
            tables, unifier, ..
        } = self.passing_borrows();
        VariantCandidates::new(tables, unifier)
    }

    fn variable_linking(&mut self) -> VariableLinking<'_> {
        VariableLinking::new(self.unifier, &self.declarations.traits().table)
    }

    fn entry_success(&mut self) -> EntrySuccess<'_> {
        EntrySuccess::new(self.unifier, &self.declarations.types().enums)
    }
}
