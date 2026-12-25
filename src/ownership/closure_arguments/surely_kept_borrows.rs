use super::held_borrows::HeldBorrows;
use super::result_lifetimes::ResultLifetimes;
use crate::ownership::kept_borrows::{CopiedReferences, KeptBorrows};
use crate::types::{DefinitionTable, Type, TypedExpr, TypedProgram};

pub struct SurelyKeptBorrows<'p> {
    borrows: HeldBorrows<'p>,
    results: ResultLifetimes<'p>,
}

impl<'p> SurelyKeptBorrows<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            borrows: HeldBorrows::new(program),
            results: ResultLifetimes::new(definitions),
        }
    }
}

impl KeptBorrows for SurelyKeptBorrows<'_> {
    fn part_keeps_every_borrow(&self, part: &Type, whole: &Type) -> bool {
        self.borrows.all_fit_in(part, whole)
    }

    fn copied_references(&self) -> CopiedReferences {
        CopiedReferences::LoseTheirLoans
    }

    fn references_share_a_lifetime_in(&self, result: &TypedExpr) -> bool {
        self.results.are_shared_between_references_of(result)
    }
}
