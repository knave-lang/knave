use super::holdings::Holdings;
use super::lender::Lender;
use super::lending::Lending;
use super::loan_depth::LoanDepth;

#[derive(Clone, PartialEq, Eq)]
pub struct CapturedPlace {
    pub lending: Lending,
    pub depth: LoanDepth,
}

impl CapturedPlace {
    pub fn held(&self, lender: &mut Lender<'_, '_>) -> Holdings {
        let held = lender.hold(self.lending.clone());
        (0..self.depth.index()).fold(held, |held, _| held.within())
    }
}
