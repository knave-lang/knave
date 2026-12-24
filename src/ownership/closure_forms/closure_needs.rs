use rustc_hash::FxHashSet;

use super::borrow_question::BorrowQuestion;
use super::definition_borrows::DefinitionBorrows;
use super::lending_closure_use::LendingClosureUse;
use super::tie_search::TieSearch;
use crate::core::BindingId;
use crate::ownership::regions::LendingClosures;
use crate::types::{Parameterized, TypedLambda};

pub(super) struct ClosureNeeds<'n, 'e> {
    borrows: &'n DefinitionBorrows<'e>,
    lending: &'n LendingClosures,
    uses: Vec<LendingClosureUse<'e>>,
    tied: FxHashSet<BindingId>,
    refused: FxHashSet<BindingId>,
    kept: FxHashSet<BindingId>,
}

impl<'n, 'e> ClosureNeeds<'n, 'e> {
    pub(super) fn new(
        borrows: &'n DefinitionBorrows<'e>,
        lending: &'n LendingClosures,
        uses: Vec<LendingClosureUse<'e>>,
    ) -> Self {
        Self {
            borrows,
            lending,
            uses,
            tied: FxHashSet::default(),
            refused: FxHashSet::default(),
            kept: FxHashSet::default(),
        }
    }

    pub(super) fn settled(mut self) -> (FxHashSet<BindingId>, FxHashSet<BindingId>) {
        self.tie_each_that_needs_it();
        while self.keeps_one_whose_result_is_untraced() {
            self.tie_each_that_needs_it();
        }
        (self.tied, self.refused)
    }

    fn tie_each_that_needs_it(&mut self) {
        self.tied.clear();
        self.refused.clear();
        while self.grows() {}
    }

    fn grows(&mut self) -> bool {
        let known = self.tied.len();
        let mut search = TieSearch::new(self.borrows, &self.tied, BorrowQuestion::IsShort);
        let (refused, tied): (Vec<BindingId>, Vec<BindingId>) = (self.uses.iter())
            .filter_map(|closure_use| search.closure_to_tie(closure_use, &self.uses))
            .flat_map(|closure| self.lending.parameters_of(closure))
            .filter(|parameter| !self.kept.contains(parameter))
            .partition(|parameter| self.lending.meet(*parameter));
        self.refused.extend(refused);
        self.tied.extend(tied);
        self.tied.len() > known
    }

    fn keeps_one_whose_result_is_untraced(&mut self) -> bool {
        let untraced: Vec<BindingId> = (self.borrows.aliases.closures())
            .map(|closure| closure.lambda)
            .filter(|closure| self.goes_untraced_to_a_kept_closure(closure))
            .flat_map(Parameterized::parameter_bindings)
            .filter(|parameter| self.tied.contains(parameter))
            .collect();
        let known = self.kept.len();
        self.kept.extend(untraced);
        self.kept.len() > known
    }

    fn goes_untraced_to_a_kept_closure(&self, closure: &'e TypedLambda) -> bool {
        let question = BorrowQuestion::MayBeAShortResultOf(closure);
        let mut search = TieSearch::new(self.borrows, &self.tied, question);
        (self.uses.iter()).any(|closure_use| {
            (search.closure_that_receives_one(closure_use, &self.uses))
                .is_some_and(|receiver| !self.is_tied(receiver))
        })
    }

    fn is_tied(&self, closure: &TypedLambda) -> bool {
        (closure.parameter_bindings()).any(|parameter| self.tied.contains(&parameter))
    }
}
