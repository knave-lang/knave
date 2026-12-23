use rustc_hash::FxHashSet;

use super::definition_borrows::DefinitionBorrows;
use super::lending_closure_use::LendingClosureUse;
use super::tie_search::TieSearch;
use crate::core::BindingId;
use crate::ownership::regions::LendingClosures;

pub(super) struct ClosureNeeds<'n, 'e> {
    borrows: &'n DefinitionBorrows<'e>,
    lending: &'n LendingClosures,
    uses: Vec<LendingClosureUse<'e>>,
    tied: FxHashSet<BindingId>,
    refused: FxHashSet<BindingId>,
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
        }
    }

    pub(super) fn settled(mut self) -> (FxHashSet<BindingId>, FxHashSet<BindingId>) {
        while self.grows() {}
        (self.tied, self.refused)
    }

    fn grows(&mut self) -> bool {
        let known = self.tied.len();
        let mut search = TieSearch::new(self.borrows, self.lending, &self.tied);
        let (refused, tied): (Vec<BindingId>, Vec<BindingId>) = (self.uses.iter())
            .filter_map(|closure_use| search.closure_to_tie(closure_use, &self.uses))
            .flat_map(|closure| self.lending.parameters_of(closure))
            .partition(|parameter| self.lending.meet(*parameter));
        self.refused.extend(refused);
        self.tied.extend(tied);
        self.tied.len() > known
    }
}
