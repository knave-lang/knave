use rustc_hash::FxHashSet;

use super::borrow_question::BorrowQuestion;
use super::definition_borrows::DefinitionBorrows;
use super::ending_block::EndingBlock;
use super::ending_blocks::EndingBlocks;
use super::lending_closure_use::LendingClosureUse;
use super::short_borrow_search::ShortBorrowSearch;
use super::tie_search::TieSearch;
use crate::core::BindingId;
use crate::ownership::regions::LendingClosures;
use crate::types::{TypedDefinition, TypedLambda, TypedProgram};

pub(super) struct BlockTemporaries<'s, 'e> {
    program: &'e TypedProgram,
    borrows: &'s DefinitionBorrows<'e>,
    lending: &'s LendingClosures,
}

impl<'s, 'e> BlockTemporaries<'s, 'e> {
    pub(super) fn new(
        program: &'e TypedProgram,
        borrows: &'s DefinitionBorrows<'e>,
        lending: &'s LendingClosures,
    ) -> Self {
        Self {
            program,
            borrows,
            lending,
        }
    }

    pub(super) fn parameters_of_their_closures(
        &self,
        definition: &'e TypedDefinition,
        uses: &[LendingClosureUse<'e>],
    ) -> FxHashSet<BindingId> {
        let blocks = EndingBlocks::in_definition(self.program, self.borrows.calls, definition);
        let lending_one_out = (self.borrows.aliases.closures())
            .map(|closure| closure.lambda)
            .filter(|closure| {
                blocks
                    .iter()
                    .any(|block| self.lends_one_out(closure, *block))
            });
        let receiving_one = (blocks.iter())
            .filter(|block| self.lets_one_out(**block, BorrowQuestion::MayBeATemporaryOf(**block)))
            .flat_map(|block| self.receivers_of_one_from(*block, uses));
        lending_one_out
            .chain(receiving_one)
            .flat_map(|closure| self.lending.parameters_of(closure))
            .collect()
    }

    fn lends_one_out(&self, closure: &'e TypedLambda, block: EndingBlock<'e>) -> bool {
        self.lets_one_out(
            block,
            BorrowQuestion::MayBeATemporaryThrough(closure, block),
        )
    }

    fn lets_one_out(&self, block: EndingBlock<'e>, question: BorrowQuestion<'e>) -> bool {
        let mut search = ShortBorrowSearch::new(self.borrows, self.lending.parameters(), question);
        (block.result()).is_some_and(|result| search.is_result(result))
    }

    fn receivers_of_one_from(
        &self,
        block: EndingBlock<'e>,
        uses: &[LendingClosureUse<'e>],
    ) -> Vec<&'e TypedLambda> {
        let question = BorrowQuestion::MayComeOutOf(block);
        let mut search = TieSearch::new(self.borrows, self.lending.parameters(), question);
        (uses.iter())
            .filter_map(|closure_use| search.closure_that_receives_one(closure_use, uses))
            .collect()
    }
}
