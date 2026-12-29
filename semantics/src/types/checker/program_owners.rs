use super::TypeChecker;
use crate::types::checked_program_owners::CheckedProgramOwners;

impl From<TypeChecker> for CheckedProgramOwners {
    fn from(checker: TypeChecker) -> Self {
        Self {
            bindings: checker.bindings,
            declarations: checker.declarations,
            collected: checker.collected,
            generics: checker.generics,
            implied_bounds: checker.schemes.implied_bounds,
            deferred: checker.deferred,
            records: checker.records,
            reports: checker.reports,
        }
    }
}
