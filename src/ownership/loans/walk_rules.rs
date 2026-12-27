use super::certain_holdings::CertainHoldings;
use super::every_borrow_kept::EveryBorrowKept;
use super::every_tie::EveryTie;
use super::holding_rules::HoldingRules;
use super::loan_rules::LoanRules;
use super::possible_holdings::PossibleHoldings;
use crate::types::TypedProgram;

pub struct WalkRules<'p> {
    loans: LoanRules<'p>,
    holding: Box<dyn HoldingRules + 'p>,
}

impl<'p> WalkRules<'p> {
    pub fn of_places(program: &'p TypedProgram) -> Self {
        let ties = EveryTie::in_program(program);
        Self::holding(
            program,
            CertainHoldings::new(program, ties, EveryBorrowKept),
        )
    }

    pub fn of_temporaries(program: &'p TypedProgram) -> Self {
        Self::holding(program, PossibleHoldings)
    }

    pub fn holding(program: &'p TypedProgram, holding: impl HoldingRules + 'p) -> Self {
        Self {
            loans: LoanRules::of(program),
            holding: Box::new(holding),
        }
    }

    pub fn loans(&self) -> &LoanRules<'p> {
        &self.loans
    }

    pub fn holdings(&self) -> &(dyn HoldingRules + 'p) {
        self.holding.as_ref()
    }
}
