use super::held_value::HeldValue;
use super::holdings::Holdings;
use super::item_source::ItemSource;
use super::loan_id::LoanId;

#[derive(Clone)]
pub struct PassedHoldings {
    held: Holdings,
    lent: Holdings,
    source: ItemSource,
}

pub struct PassedParts {
    pub held: Holdings,
    pub lent: Holdings,
    pub source: ItemSource,
}

impl PassedHoldings {
    pub fn lending(held: Holdings, lent: Holdings) -> Self {
        Self {
            lent,
            ..Self::from(held)
        }
    }

    pub fn read_through(self, source: ItemSource) -> Self {
        Self { source, ..self }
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

    pub fn into_parts(self) -> PassedParts {
        PassedParts {
            held: self.held,
            lent: self.lent,
            source: self.source,
        }
    }
}

impl From<Holdings> for PassedHoldings {
    fn from(held: Holdings) -> Self {
        Self {
            held,
            lent: Holdings::default(),
            source: ItemSource::Unknown,
        }
    }
}

impl From<PassedHoldings> for Holdings {
    fn from(passed: PassedHoldings) -> Self {
        passed.held.merged(passed.lent)
    }
}
