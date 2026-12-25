mod reassigned_lenders;
mod struct_borrow_walk;
mod struct_borrows;

use crate::core::BindingId;
use crate::types::{
    DefinitionTable, PlacedCopy, StoredLenders, TypedBinder, TypedDefinition, TypedLambda,
    TypedProgram,
};
use reassigned_lenders::ReassignedLenders;
use struct_borrow_walk::StructBorrowWalk;
use struct_borrows::StructBorrows;

pub struct StoredLending<'p> {
    program: &'p TypedProgram,
    candidates: Vec<LendingCandidate<'p>>,
}

struct LendingCandidate<'p> {
    copy: BindingId,
    reader: BindingId,
    position: usize,
    lambda: &'p TypedLambda,
    parameter: &'p TypedBinder,
}

impl<'p> StoredLending<'p> {
    pub fn of(program: &'p TypedProgram) -> StoredLenders {
        let definitions = DefinitionTable::of(program);
        let candidates = (program.ownership.field_copies.placed().iter())
            .filter_map(|(copy, placed)| Some((definitions.definition(copy)?, placed)))
            .flat_map(|(copy, placed)| Self::candidates_of(copy, placed))
            .collect();
        Self {
            program,
            candidates,
        }
        .settled()
    }

    fn candidates_of(
        copy: &'p TypedDefinition,
        placed: &'p PlacedCopy,
    ) -> impl Iterator<Item = LendingCandidate<'p>> {
        (copy.value.lambda_value().into_iter())
            .flat_map(|lambda| lambda.params.iter().enumerate().map(move |at| (lambda, at)))
            .filter(|(_, (_, parameter))| {
                placed.shares(parameter.binding) && parameter.ty.is_reference()
            })
            .map(|(lambda, (position, parameter))| LendingCandidate {
                copy: copy.binding,
                reader: placed.reader(),
                position,
                lambda,
                parameter,
            })
    }

    fn settled(&self) -> StoredLenders {
        let mut lenders = self.lenders_where(|_| true);
        loop {
            let kept = self.lenders_where(|candidate| {
                lenders.include(candidate.copy, candidate.position)
                    && !self.lends_its_struct(candidate, &lenders)
                    && !self.takes_a_lent_struct(candidate, &lenders)
            });
            if kept == lenders {
                return kept;
            }
            lenders = kept;
        }
    }

    fn lenders_where(&self, lends: impl Fn(&LendingCandidate) -> bool) -> StoredLenders {
        (self.candidates.iter())
            .filter(|candidate| lends(candidate))
            .flat_map(|candidate| {
                [candidate.copy, candidate.reader].map(|function| (function, candidate.position))
            })
            .collect()
    }

    fn lends_its_struct(&self, candidate: &LendingCandidate, lenders: &StoredLenders) -> bool {
        (self.walk(candidate, lenders)).leaves(&candidate.lambda.body)
    }

    fn takes_a_lent_struct(&self, taker: &LendingCandidate, lenders: &StoredLenders) -> bool {
        (self.candidates.iter())
            .filter(|lent| lent.copy == taker.copy && !lenders.include(lent.copy, lent.position))
            .any(|lent| {
                let walk = self.walk(lent, lenders);
                walk.reaches_next_value_at(taker.position, &lent.lambda.body)
            })
    }

    fn walk<'w>(
        &self,
        candidate: &LendingCandidate<'w>,
        lenders: &'w StoredLenders,
    ) -> StructBorrowWalk<'w>
    where
        'p: 'w,
    {
        let borrows = StructBorrows::new(self.program, lenders, candidate.parameter.binding);
        let reassigned = ReassignedLenders::new(candidate.copy, candidate.lambda, lenders);
        StructBorrowWalk::new(borrows, reassigned)
    }
}
