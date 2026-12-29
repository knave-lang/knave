use rustc_hash::FxHashSet;

use super::lending_help::LendingHelp;
use super::lent_borrows::LentBorrows;
use super::lent_parameter_search::LentParameterSearch;
use super::lent_parameters::LentParameters;
use super::mode_mismatch::ModeMismatch;
use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics, Help, HelpReplacement};
use crate::ownership::move_reconciliation::{FoundMove, MovedParameter};
use crate::types::DefinitionTable;

pub struct AdvisedReports<'p> {
    parameters: LentParameters<'p>,
    help: LendingHelp<'p>,
    definitions: &'p DefinitionTable<'p>,
    advised: FxHashSet<BindingId>,
}

impl<'p> AdvisedReports<'p> {
    pub fn new(
        parameters: LentParameters<'p>,
        help: LendingHelp<'p>,
        definitions: &'p DefinitionTable<'p>,
    ) -> Self {
        Self {
            parameters,
            help,
            definitions,
            advised: FxHashSet::default(),
        }
    }

    pub fn of(mut self, moves: Vec<FoundMove>, modes: Vec<ModeMismatch>) -> Diagnostics {
        let (at_lenders, at_callers): (Vec<_>, Vec<_>) = (moves.into_iter())
            .partition(|found| matches!(found.moved_parameter, Some(MovedParameter::Used(_))));
        let moved = (at_lenders.into_iter().chain(at_callers)).map(|found| {
            (
                found.moved_parameter.map(MovedParameter::binding),
                found.diagnostic,
            )
        });
        let mismatched = (modes.into_iter())
            .map(|mismatch| (self.accepting_once_lent(&mismatch), mismatch.diagnostic));
        let reports: Vec<_> = moved.chain(mismatched).collect();
        (reports.into_iter())
            .filter_map(|(parameter, diagnostic)| self.advised(parameter, diagnostic))
            .collect()
    }

    fn accepting_once_lent(&self, mismatch: &ModeMismatch) -> Option<BindingId> {
        let parameter = mismatch.parameter;
        let lent = LentParameterSearch::new(&self.parameters).of(parameter)?;
        let is_lender = (lent.lenders.iter()).any(|lender| lender.parameter == parameter);
        let accepts = self.borrows().once_lent(parameter, &lent) == mismatch.passed;
        (!is_lender && accepts).then_some(parameter)
    }

    fn borrows(&self) -> LentBorrows<'_> {
        LentBorrows::new(&self.parameters, self.definitions)
    }

    fn advised(
        &mut self,
        parameter: Option<BindingId>,
        diagnostic: Diagnostic,
    ) -> Option<Diagnostic> {
        let Some(helps) = parameter.and_then(|parameter| self.helps_to_lend(parameter)) else {
            return Some(diagnostic);
        };
        let (lender, help) =
            (helps.into_iter()).find(|(lender, _)| !self.advised.contains(lender))?;
        self.advised.insert(lender);
        Some(HelpReplacement::of_each_different([help].iter()).applied_to(diagnostic))
    }

    fn helps_to_lend(&self, parameter: BindingId) -> Option<Vec<(BindingId, Help)>> {
        let lent = LentParameterSearch::new(&self.parameters).of(parameter)?;
        (lent.lenders.iter())
            .map(|lender| {
                let place = self.parameters.place(lender.parameter)?;
                let borrow = self.borrows().of_lender(lender, &lent)?;
                Some((lender.parameter, self.help.of(lender, place, borrow)?))
            })
            .collect()
    }
}
