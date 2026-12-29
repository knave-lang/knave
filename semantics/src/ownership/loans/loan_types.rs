use super::borrow_holding_types::BorrowHoldingTypes;
use super::destructor_reads::DestructorReads;
use crate::types::TypedProgram;

pub struct LoanTypes<'p> {
    pub borrow_holding: BorrowHoldingTypes<'p>,
    pub destructor_reads: DestructorReads<'p>,
}

impl<'p> LoanTypes<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            borrow_holding: BorrowHoldingTypes::new(program),
            destructor_reads: DestructorReads::new(program),
        }
    }
}
