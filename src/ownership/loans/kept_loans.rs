use super::capture_sets::CaptureSets;
use super::kept_captures::KeptCaptures;
use super::loan_id::LoanId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct KeptLoans {
    captures: KeptCaptures,
    only_of_places: bool,
}

impl KeptLoans {
    pub const ALL: Self = Self {
        captures: KeptCaptures::All,
        only_of_places: false,
    };

    pub fn captures(self) -> KeptCaptures {
        self.captures
    }

    pub fn narrowed(self, kept: KeptCaptures) -> Self {
        Self {
            captures: self.captures.narrowed(kept),
            ..self
        }
    }

    pub fn of_places(self) -> Self {
        Self {
            only_of_places: true,
            ..self
        }
    }

    pub fn include(self, loan: LoanId, captures: &CaptureSets) -> bool {
        captures.keeps(self.captures, loan) && !self.leave_out(loan, captures)
    }

    fn leave_out(self, loan: LoanId, captures: &CaptureSets) -> bool {
        let is_captured = !captures.keeps(KeptCaptures::Nothing, loan);
        self.only_of_places && loan.lends_a_temporary() && !is_captured
    }
}

#[cfg(test)]
mod tests {
    use super::KeptLoans;
    use crate::ownership::loans::capture_sets::CaptureSets;
    use crate::ownership::loans::kept_captures::KeptCaptures;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::sorted_set::SortedSet;

    #[test]
    fn loans_kept_of_places_leave_out_the_loan_of_a_temporary() {
        let of_places = KeptLoans::ALL.of_places();
        let captures = CaptureSets::default();
        assert!(of_places.include(LoanId::new(0), &captures));
        assert!(!of_places.include(LoanId::of_temporary(0), &captures));
    }

    #[test]
    fn loans_kept_of_places_include_the_loan_of_a_captured_temporary() {
        let of_places = KeptLoans::ALL.of_places();
        let temporary = LoanId::of_temporary(0);
        let captured = SortedSet::from_iter([temporary]);
        let captures = CaptureSets::new(captured.clone(), captured);
        assert!(of_places.include(temporary, &captures));
        assert!(
            !of_places
                .narrowed(KeptCaptures::Nothing)
                .include(temporary, &captures)
        );
    }
}
