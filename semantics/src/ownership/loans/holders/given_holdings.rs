use crate::core::BindingId;
use crate::ownership::loans::holdings::Holdings;
use crate::ownership::loans::loan_id::LoanId;
use crate::ownership::loans::point_id::PointId;

pub struct GivenHoldings {
    pub point: PointId,
    pub binding: BindingId,
    pub held: Holdings,
}

impl GivenHoldings {
    pub fn lend_directly(&self, loan: LoanId) -> bool {
        self.held.loans().any(|(_, lent)| lent == loan)
    }
}
