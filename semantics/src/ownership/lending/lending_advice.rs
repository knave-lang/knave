use super::function_modes::FunctionModes;
use super::lending_edits::LendingEdits;
use super::mode_mismatch::ModeMismatch;
use crate::diagnostic::{Diagnostic, Diagnostics, EditProposal, ProposedEdits};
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

    pub fn applied_to(self, moves: Vec<FoundMove>, mismatches: Vec<ModeMismatch>) -> Diagnostics {
        if moves.is_empty() && mismatches.is_empty() {
            return Diagnostics::default();
        }
        let edits = LendingEdits::new(self.program, self.modes, self.definitions);
        let moved = (moves.into_iter()).map(|found| Self::of_move(found, &edits));
        let mismatched = (mismatches.into_iter()).map(|found| Self::of_mismatch(found, &edits));
        moved.chain(mismatched).collect()
    }

    fn of_move(found: FoundMove, edits: &LendingEdits<'_>) -> Diagnostic {
        let proposed = match found.moved_parameter {
            Some(MovedParameter::Used(parameter)) => {
                ProposedEdits::at_their_parameter(edits.to_lend(parameter))
            }
            Some(MovedParameter::TakenBy(parameter)) => {
                ProposedEdits::elsewhere(edits.to_lend(parameter))
            }
            None => ProposedEdits::default(),
        };
        EditProposal::added_to(found.diagnostic, proposed)
    }

    fn of_mismatch(mismatch: ModeMismatch, edits: &LendingEdits<'_>) -> Diagnostic {
        let proposed = ProposedEdits::elsewhere(edits.to_lend_through(mismatch.parameter));
        EditProposal::added_to(mismatch.diagnostic, proposed)
    }
}
