use super::coerced_reads::CoercedReads;
use super::held_borrows::HeldBorrows;
use crate::ownership::kept_borrows::KeptBorrows;
use crate::types::{DefinitionTable, Type, TypedExpr, TypedProgram};

pub struct SurelyKeptBorrows<'p> {
    borrows: HeldBorrows<'p>,
    coerced: CoercedReads<'p>,
}

impl<'p> SurelyKeptBorrows<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            borrows: HeldBorrows::new(program),
            coerced: CoercedReads::new(program, definitions),
        }
    }
}

impl KeptBorrows for SurelyKeptBorrows<'_> {
    fn part_keeps_every_borrow(&self, part: &Type, whole: &Type) -> bool {
        self.borrows.all_fit_in(part, whole)
    }

    fn layers_coerced_away(&self, read: &TypedExpr) -> usize {
        self.coerced.layers_coerced_away(read)
    }
}
