use super::loan_hold::LoanHold;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeptCaptures {
    All,
    Items,
    ResultCaptures,
    Nothing,
}

impl KeptCaptures {
    pub fn narrowed(self, to: Self) -> Self {
        self.max(to)
    }

    pub fn include(self, hold: LoanHold) -> bool {
        match self {
            Self::All | Self::Items => true,
            Self::ResultCaptures => hold != LoanHold::Capture,
            Self::Nothing => hold == LoanHold::Outright,
        }
    }

    pub fn include_what_computes(self) -> bool {
        matches!(self, Self::All | Self::ResultCaptures)
    }
}

#[cfg(test)]
mod tests {
    use super::{KeptCaptures, LoanHold};

    #[test]
    fn narrowing_keeps_the_fewer_captures_of_the_two() {
        let all = KeptCaptures::All;
        let kept = KeptCaptures::ResultCaptures;
        let nothing = KeptCaptures::Nothing;
        assert_eq!(all.narrowed(all), all);
        assert_eq!(all.narrowed(kept), kept);
        assert_eq!(kept.narrowed(all), kept);
        assert_eq!(kept.narrowed(nothing), nothing);
        assert_eq!(nothing.narrowed(kept), nothing);
    }

    #[test]
    fn only_all_captures_and_result_captures_include_what_computes() {
        assert!(KeptCaptures::All.include_what_computes());
        assert!(KeptCaptures::ResultCaptures.include_what_computes());
        assert!(!KeptCaptures::Items.include_what_computes());
        assert!(!KeptCaptures::Nothing.include_what_computes());
    }

    #[test]
    fn a_result_keeps_only_the_captures_its_returned_closures_keep() {
        assert!(KeptCaptures::ResultCaptures.include(LoanHold::Outright));
        assert!(KeptCaptures::ResultCaptures.include(LoanHold::ResultCapture));
        assert!(!KeptCaptures::ResultCaptures.include(LoanHold::Capture));
    }

    #[test]
    fn only_a_loan_held_outright_outlasts_every_capture() {
        assert!(KeptCaptures::Nothing.include(LoanHold::Outright));
        assert!(!KeptCaptures::Nothing.include(LoanHold::ResultCapture));
        assert!(KeptCaptures::Items.include(LoanHold::Capture));
    }
}
