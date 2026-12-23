use super::held_value::HeldValue;
use super::holdings::Holdings;
use super::loan_id::LoanId;

pub struct PassedHoldings {
    held: Holdings,
    lent: Holdings,
}

impl PassedHoldings {
    pub fn kept(held: Holdings) -> Self {
        Self {
            held,
            lent: Holdings::default(),
        }
    }

    pub fn lending(held: Holdings, lent: Holdings) -> Self {
        Self { held, lent }
    }

    pub fn beneath(&self) -> Holdings {
        self.held.referent()
    }

    pub fn is_empty(&self) -> bool {
        self.loans().next().is_none() && self.values().next().is_none()
    }

    pub fn loans(&self) -> impl Iterator<Item = LoanId> + '_ {
        self.held
            .loans()
            .chain(self.lent.loans())
            .map(|(_, loan)| loan)
    }

    pub fn values(&self) -> impl Iterator<Item = HeldValue> + '_ {
        self.held.values().chain(self.lent.values())
    }

    pub fn into_parts(self) -> (Holdings, Holdings) {
        (self.held, self.lent)
    }
}

impl From<PassedHoldings> for Holdings {
    fn from(passed: PassedHoldings) -> Self {
        passed.held.merged(passed.lent)
    }
}
