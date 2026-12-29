use super::capture_sets::CaptureSets;
use super::held_value::HeldValue;
use super::kept_captures::KeptCaptures;
use super::loan_id::LoanId;
use super::slotted_loans::SlottedLoans;
use super::sorted_set::SortedSet;
use crate::ownership::loan_slots::{Slot, SlotLinks};

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct KnownHoldings {
    loans: SlottedLoans,
    captures: CaptureSets,
    values: SortedSet<HeldValue>,
}

impl KnownHoldings {
    pub fn narrowed(self, kept: KeptCaptures) -> Self {
        if self.captures.is_empty() && self.values.is_empty() {
            return self;
        }
        Self {
            loans: Self::loans_kept(self.loans, &self.captures, kept),
            captures: self.captures.narrowed(kept),
            values: (self.values.iter())
                .map(|value| value.narrowed(kept))
                .collect(),
        }
    }

    fn loans_kept(loans: SlottedLoans, captures: &CaptureSets, kept: KeptCaptures) -> SlottedLoans {
        if captures.is_empty() {
            return loans;
        }
        loans
            .loans()
            .filter(|(_, loan)| captures.keeps(kept, *loan))
            .collect()
    }

    pub fn captured_by(self, captures: CaptureSets) -> Self {
        Self { captures, ..self }
    }

    pub fn extend(&mut self, other: &Self) {
        self.loans.extend(other.loans.loans());
        self.captures.extend(&other.captures);
        self.values.extend(other.values.iter());
    }

    pub fn moved(self, links: &SlotLinks) -> Self {
        Self {
            loans: self.loans.moved(links),
            captures: self.captures,
            values: (self.values.iter())
                .flat_map(|value| links.moves().filter_map(move |link| value.moved(link)))
                .collect(),
        }
    }

    pub fn captures(&self) -> &CaptureSets {
        &self.captures
    }

    pub fn loans(&self) -> impl Iterator<Item = (Slot, LoanId)> + '_ {
        self.loans.loans()
    }

    pub fn values(&self) -> impl Iterator<Item = HeldValue> + '_ {
        self.values.iter()
    }
}

impl From<HeldValue> for KnownHoldings {
    fn from(value: HeldValue) -> Self {
        Self {
            values: [value].into_iter().collect(),
            ..Self::default()
        }
    }
}

impl From<(Slot, LoanId)> for KnownHoldings {
    fn from(slotted: (Slot, LoanId)) -> Self {
        Self {
            loans: [slotted].into_iter().collect(),
            ..Self::default()
        }
    }
}
