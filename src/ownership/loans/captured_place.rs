use super::holdings::Holdings;
use super::lender::Lender;
use super::lending::Lending;
use super::loan::Loan;
use super::loan_depth::LoanDepth;
use super::point_id::PointId;
use super::recorded_loan::RecordedLoan;

#[derive(Clone, PartialEq, Eq)]
pub struct CapturedPlace {
    pub lending: Lending,
    pub depth: LoanDepth,
}

impl CapturedPlace {
    pub fn held(&self, point: PointId, lender: &mut Lender<'_, '_>) -> Holdings {
        let held = lender.hold(RecordedLoan::Place(Loan::new(self.lending.clone(), point)));
        (0..self.depth.index()).fold(held, |held, _| held.within())
    }
}
