use super::advised_reports::AdvisedReports;
use super::borrow_conditions::BorrowConditions;
use super::function_modes::FunctionModes;
use super::lending_help::LendingHelp;
use super::lent_borrows::LentBorrows;
use super::lent_parameters::LentParameters;
use super::mode_mismatch::ModeMismatch;
use crate::diagnostic::Diagnostics;
use crate::ownership::move_reconciliation::FoundMove;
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

    pub fn applied_to(self, moves: Vec<FoundMove>, modes: Vec<ModeMismatch>) -> Diagnostics {
        if moves.is_empty() && modes.is_empty() {
            return Diagnostics::default();
        }
        let parameters = LentParameters::new(self.program, self.modes);
        let help = LendingHelp::new(self.program, self.definitions);
        let conditions = BorrowConditions::of(self.program);
        let borrows = LentBorrows::new(parameters, self.definitions, conditions);
        AdvisedReports::new(borrows, help).of(moves, modes)
    }
}
