use super::borrow_holding_types::BorrowHoldingTypes;
use super::move_rules::MoveRules;
use super::stored_references::StoredReferences;
use super::value_uses::ValueUses;
use crate::ownership::call_ties::CallTies;
use crate::ownership::kept_borrows::KeptBorrows;
use crate::ownership::one_lifetime_structs::OneLifetimeStructs;
use crate::types::TypedProgram;

pub struct LoanRules<'p> {
    program: &'p TypedProgram,
    ties: Box<dyn CallTies + 'p>,
    kept: Box<dyn KeptBorrows + 'p>,
    one_lifetime: OneLifetimeStructs<'p>,
    moves: MoveRules<'p>,
    borrow_holding: BorrowHoldingTypes<'p>,
}

impl<'p> LoanRules<'p> {
    pub fn new(
        program: &'p TypedProgram,
        ties: impl CallTies + 'p,
        kept: impl KeptBorrows + 'p,
    ) -> Self {
        Self {
            program,
            ties: Box::new(ties),
            kept: Box::new(kept),
            one_lifetime: OneLifetimeStructs::new(program),
            moves: MoveRules::new(program),
            borrow_holding: BorrowHoldingTypes::new(program),
        }
    }

    pub fn move_rules(&self) -> &MoveRules<'p> {
        &self.moves
    }

    pub fn value_uses(&self) -> ValueUses<'p> {
        ValueUses::new(self.program)
    }

    pub fn ties(&self) -> &(dyn CallTies + 'p) {
        self.ties.as_ref()
    }

    pub fn kept_borrows(&self) -> &(dyn KeptBorrows + 'p) {
        self.kept.as_ref()
    }

    pub fn stored_references(&self) -> StoredReferences<'_> {
        StoredReferences::new(self.program, self.kept.as_ref(), &self.one_lifetime)
    }

    pub fn borrow_holding_types(&self) -> &BorrowHoldingTypes<'p> {
        &self.borrow_holding
    }
}
