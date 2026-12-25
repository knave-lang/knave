use rustc_hash::FxHashSet;

use super::borrow_question::BorrowQuestion;
use super::definition_borrows::DefinitionBorrows;
use super::ending_block::EndingBlock;
use super::ending_blocks::EndingBlocks;
use super::short_borrow_search::ShortBorrowSearch;
use crate::core::BindingId;
use crate::ownership::regions::LendingClosures;
use crate::types::{TypedExpr, TypedLambda, TypedProgram};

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

    pub(super) fn parameters_that_lend_one_out(
        &self,
        value: &'e TypedExpr,
    ) -> FxHashSet<BindingId> {
        let blocks = EndingBlocks::in_value(self.program, self.borrows.calls, value);
        (self.borrows.aliases.closures())
            .filter(|closure| {
                (blocks.iter()).any(|block| self.lends_one_out(closure.lambda, *block))
            })
            .flat_map(|closure| self.lending.parameters_of(closure.lambda))
            .collect()
    }

    fn lends_one_out(&self, closure: &'e TypedLambda, block: EndingBlock<'e>) -> bool {
        let question = BorrowQuestion::MayBeATemporaryThrough(closure, block);
        let mut search = ShortBorrowSearch::new(self.borrows, self.lending.parameters(), question);
        (block.result()).is_some_and(|result| search.is_result(result))
    }
}
