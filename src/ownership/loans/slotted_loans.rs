use super::loan_id::LoanId;
use super::sorted_set::SortedSet;
use crate::ownership::loan_slots::{Slot, SlotLinks};

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct SlottedLoans {
    loans: SortedSet<(Slot, LoanId)>,
}

impl SlottedLoans {
    pub fn insert(&mut self, slot: Slot, loan: LoanId) {
        self.loans.insert((slot, loan));
    }

    pub fn is_empty(&self) -> bool {
        self.loans.is_empty()
    }

    pub fn holds(&self, slot: Slot, loan: LoanId) -> bool {
        self.loans.contains(&(slot, loan))
    }

    pub fn loans(&self) -> impl Iterator<Item = (Slot, LoanId)> + '_ {
        self.loans.iter()
    }

    pub fn moved(&self, links: &SlotLinks) -> Self {
        let mut moved = Self::default();
        for (slot, loan) in self.loans() {
            moved.extend(links.carry(slot).map(|slot| (slot, loan)));
        }
        moved
    }
}

impl Extend<(Slot, LoanId)> for SlottedLoans {
    fn extend<T: IntoIterator<Item = (Slot, LoanId)>>(&mut self, loans: T) {
        for (slot, loan) in loans {
            self.insert(slot, loan);
        }
    }
}

impl FromIterator<(Slot, LoanId)> for SlottedLoans {
    fn from_iter<T: IntoIterator<Item = (Slot, LoanId)>>(loans: T) -> Self {
        let mut slotted = Self::default();
        slotted.extend(loans);
        slotted
    }
}

#[cfg(test)]
mod tests {
    use super::SlottedLoans;
    use crate::ownership::loan_slots::{Slot, SlotLinks, SlotMove, SlotPath};
    use crate::ownership::loans::loan_id::LoanId;

    #[test]
    fn a_loan_moves_along_each_link_that_starts_at_its_slot() {
        let loan = LoanId::new(1);
        let held: SlottedLoans = [(Slot::TOP, loan)].into_iter().collect();
        let within = Slot::exact(SlotPath::REFERENT);
        let both = SlotLinks::from_iter([SlotMove::STAY, SlotMove::INTO_A_REFERENCE]);
        let moved = held.moved(&both);
        assert!(moved.holds(Slot::TOP, loan) && moved.holds(within, loan));
        let referent = held.moved(&SlotLinks::from_iter([SlotMove::TO_THE_REFERENT]));
        assert!(referent.is_empty());
    }
}
