use super::borrow_holding_types::BorrowHoldingTypes;
use super::kept_names::KeptNames;
use super::stored_references::StoredReferences;
use super::type_moves::TypeMoves;
use super::value_uses::ValueUses;
use crate::ownership::call_ties::CallTies;
use crate::ownership::kept_borrows::KeptBorrows;
use crate::ownership::one_lifetime_structs::OneLifetimeStructs;
use crate::types::TypedProgram;
use crate::types::owners::PlainDrop;

pub struct LoanRules<'p> {
    program: &'p TypedProgram,
    ties: Box<dyn CallTies + 'p>,
    kept: Box<dyn KeptBorrows + 'p>,
    one_lifetime: OneLifetimeStructs<'p>,
    moves: TypeMoves<'p>,
    borrow_holding: BorrowHoldingTypes<'p>,
    plain_drop: PlainDrop<'p>,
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
            moves: TypeMoves::new(program),
            borrow_holding: BorrowHoldingTypes::new(program),
            plain_drop: PlainDrop::new(program),
        }
    }

    pub fn type_moves(&self) -> &TypeMoves<'p> {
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

impl<'r> From<&'r LoanRules<'r>> for KeptNames<'r> {
    fn from(rules: &'r LoanRules<'r>) -> Self {
        Self::new(rules.program, &rules.plain_drop, &rules.borrow_holding)
    }
}
