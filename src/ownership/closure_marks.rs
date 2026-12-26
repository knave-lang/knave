use rustc_hash::FxHashSet;

use super::lambda_address::LambdaAddress;
use super::marked_lambda_walk::MarkedLambdaWalk;
use super::result_captures::ResultCaptures;
use super::returned_closures::ReturnedClosures;
use super::returned_lambdas::ReturnedLambdas;
use super::sunk_closures::SunkClosures;
use crate::core::BindingId;
use crate::types::{ClosureFacts, TypedProgram};

pub struct ClosureMarks {
    moves: ReturnedLambdas,
    result_captures: ResultCaptures,
    walk: MarkedLambdaWalk,
}

impl ClosureMarks {
    pub fn sink_then_mark(program: &mut TypedProgram, destroyed: &FxHashSet<BindingId>) {
        let mut returned = ReturnedClosures::in_program(program);
        while let Some(sunk) = SunkClosures::among(&returned, program, destroyed) {
            sunk.sink(program);
            returned = ReturnedClosures::in_program(program);
        }
        Self::of(&returned, program).write(program);
    }

    fn of(returned: &ReturnedClosures<'_>, program: &TypedProgram) -> Self {
        let moves = ReturnedLambdas::of(returned, program);
        let result_captures = ResultCaptures::of(returned);
        let marked: FxHashSet<_> = moves.marked().chain(result_captures.marked()).collect();
        Self {
            walk: MarkedLambdaWalk::new(marked, returned.nesting()),
            moves,
            result_captures,
        }
    }

    fn write(&self, program: &mut TypedProgram) {
        self.walk
            .write(program, |lambda, facts| self.write_facts(lambda, facts));
    }

    fn write_facts(&self, lambda: LambdaAddress, facts: &mut ClosureFacts) {
        self.moves.write(lambda, facts);
        self.result_captures.write(lambda, facts);
    }
}
