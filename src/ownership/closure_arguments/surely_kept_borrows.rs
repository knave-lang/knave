use rustc_hash::FxHashSet;

use super::held_borrows::HeldBorrows;
use crate::ownership::every_borrow_kept::EveryBorrowKept;
use crate::ownership::kept_borrows::KeptBorrows;
use crate::types::{DefinitionTable, Lifetime, Type, TypeLifetimes, TypedExpr, TypedProgram};

pub struct SurelyKeptBorrows<'p> {
    borrows: HeldBorrows<'p>,
    definitions: &'p DefinitionTable<'p>,
}

impl<'p> SurelyKeptBorrows<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            borrows: HeldBorrows::new(program),
            definitions,
        }
    }

    fn ties_two_references_of_its_result(&self, callee: &TypedExpr) -> bool {
        let definition = self.definitions.called_definition(callee);
        match definition.map(|found| &found.value.ty) {
            Some(Type::Function(_, _, declared)) => Self::repeats_a_lifetime(declared),
            _ => false,
        }
    }

    fn repeats_a_lifetime(declared: &Type) -> bool {
        let lifetimes = TypeLifetimes::of(declared).all();
        let distinct: FxHashSet<Lifetime> = lifetimes.iter().copied().collect();
        distinct.len() != lifetimes.len()
    }
}

impl KeptBorrows for SurelyKeptBorrows<'_> {
    fn part_keeps_every_borrow(&self, part: &Type, whole: &Type) -> bool {
        self.borrows.all_fit_in(part, whole)
    }

    fn result_before_coercion<'e>(&self, callee: &'e TypedExpr) -> Option<&'e Type> {
        if self.ties_two_references_of_its_result(callee) {
            return None;
        }
        EveryBorrowKept.result_before_coercion(callee)
    }
}
