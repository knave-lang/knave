use super::function_modes::FunctionModes;
use super::lending_edits::LendingEdits;
use super::mode_mismatch::ModeMismatch;
use super::ownership_need::OwnershipNeed;
use crate::diagnostic::{Diagnostic, Diagnostics, ProposedEdits, TrialFacts, TrialFactsAccess};
use crate::ownership::move_reconciliation::{FoundMove, MovedParameter};
use crate::types::{DefinitionTable, TypedProgram};

pub struct LendingAdvice<'p> {
    program: &'p TypedProgram,
    modes: FunctionModes<'p>,
    definitions: &'p DefinitionTable<'p>,
}

impl<'p> LendingAdvice<'p> {
    pub fn new(
        program: &'p TypedProgram,
        modes: FunctionModes<'p>,
        definitions: &'p DefinitionTable<'p>,
    ) -> Self {
        Self {
            program,
            modes,
            definitions,
        }
    }

    pub fn applied_to(
        self,
        moves: Vec<FoundMove>,
        mismatches: Vec<ModeMismatch>,
        needs: Vec<OwnershipNeed>,
    ) -> Diagnostics {
        if moves.is_empty() && mismatches.is_empty() && needs.is_empty() {
            return Diagnostics::default();
        }
        let edits = LendingEdits::new(self.program, self.modes, self.definitions);
        let moved = (moves.into_iter()).map(|found| Self::of_move(found, &edits));
        let mismatched = (mismatches.into_iter()).map(|found| Self::of_mismatch(found, &edits));
        let needed = (needs.into_iter()).map(|found| Self::of_need(found, &edits));
        moved.chain(mismatched).chain(needed).collect()
    }

    fn of_move(found: FoundMove, edits: &LendingEdits<'_>) -> Diagnostic {
        let Some(moved) = found.moved_parameter else {
            return found.diagnostic;
        };
        let parameter = moved.binding();
        let lent = edits.to_lend(parameter);
        let proposed = match moved {
            MovedParameter::Used(_) => ProposedEdits::at_their_parameter(lent),
            MovedParameter::TakenBy(_) => ProposedEdits::elsewhere(lent),
        };
        let facts = TrialFacts::new(proposed, edits.functions_given(parameter));
        TrialFactsAccess::recorded_on(found.diagnostic, facts)
    }

    fn of_need(need: OwnershipNeed, edits: &LendingEdits<'_>) -> Diagnostic {
        let given_to = (need.parameter).map(|parameter| edits.functions_given(parameter));
        let facts = TrialFacts::new(ProposedEdits::default(), given_to.unwrap_or_default());
        TrialFactsAccess::recorded_on(need.diagnostic, facts)
    }

    fn of_mismatch(mismatch: ModeMismatch, edits: &LendingEdits<'_>) -> Diagnostic {
        let proposed = ProposedEdits::elsewhere(edits.to_lend_through(mismatch.parameter));
        TrialFactsAccess::recorded_on(mismatch.diagnostic, TrialFacts::new(proposed, Vec::new()))
    }
}
