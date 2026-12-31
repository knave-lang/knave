use super::template_ends::TemplateEnds;
use crate::ownership::loans::borrow_holding_types::BorrowHoldingTypes;
use crate::ownership::loans::destructors::DestructorReads;
use crate::types::TypedProgram;

pub struct LoanTypes<'p> {
    pub borrow_holding: BorrowHoldingTypes<'p>,
    pub destructor_reads: DestructorReads<'p>,
    pub template_ends: TemplateEnds<'p>,
}

impl<'p> LoanTypes<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        let destructor_reads = DestructorReads::new(program);
        Self {
            borrow_holding: BorrowHoldingTypes::new(program),
            template_ends: TemplateEnds::new(program, &destructor_reads),
            destructor_reads,
        }
    }
}
