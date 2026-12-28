use std::rc::Rc;

use super::loan_check_caution::LoanCheckCaution;
use super::walk_caution::WalkCaution;
use crate::ownership::call_ties::CallTies;
use crate::ownership::every_borrow_kept::EveryBorrowKept;
use crate::ownership::kept_borrows::KeptBorrows;
use crate::ownership::result_ties::ResultTies;
use crate::types::TypedProgram;

pub struct LoanPremises<'p> {
    pub program: &'p TypedProgram,
    pub ties: Box<dyn CallTies + 'p>,
    pub kept: Box<dyn KeptBorrows + 'p>,
    pub caution: Rc<dyn WalkCaution + 'p>,
}

impl<'p> From<&'p TypedProgram> for LoanPremises<'p> {
    fn from(program: &'p TypedProgram) -> Self {
        Self {
            program,
            ties: Box::new(ResultTies::new(program)),
            kept: Box::new(EveryBorrowKept),
            caution: Rc::new(LoanCheckCaution),
        }
    }
}
