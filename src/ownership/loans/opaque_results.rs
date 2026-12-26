use super::holdings::Holdings;
use super::loan_id::LoanId;

#[derive(Default)]
pub struct OpaqueResults {
    held: Holdings,
    lent_by_calls: Holdings,
}

impl OpaqueResults {
    pub fn hold(&mut self, held: &Holdings) {
        self.held = std::mem::take(&mut self.held).merged(held.clone());
    }

    pub fn lend_by_a_call(&mut self, passed: Holdings) {
        self.lent_by_calls = std::mem::take(&mut self.lent_by_calls).merged(passed);
    }

    pub fn held(&self) -> &Holdings {
        &self.held
    }

    pub fn are_lent_by_a_call(&self, loan: LoanId) -> bool {
        (self.lent_by_calls.loans()).any(|(_, lent)| lent == loan)
    }
}
