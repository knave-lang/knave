use super::captured_loans::CapturedLoans;
use crate::ownership::loans::kept_captures::KeptCaptures;
use crate::ownership::loans::loan_id::LoanId;
use crate::ownership::loans::sorted_set::SortedSet;

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct CaptureSets {
    loans: Option<Box<CapturedLoans>>,
}

impl CaptureSets {
    pub fn new(all: SortedSet<LoanId>, result_captures: SortedSet<LoanId>) -> Self {
        Self {
            loans: (!all.is_empty()).then(|| Box::new(CapturedLoans::new(all, result_captures))),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.loans.is_none()
    }

    pub fn keeps(&self, kept: KeptCaptures, loan: LoanId) -> bool {
        (self.loans.as_ref()).is_none_or(|loans| loans.keep(kept, loan))
    }

    pub fn narrowed(&self, kept: KeptCaptures) -> Self {
        match (kept, &self.loans) {
            (KeptCaptures::All, _) => self.clone(),
            (KeptCaptures::ResultCaptures, Some(loans)) => {
                let result_captures = loans.result_captures();
                Self::new(result_captures.clone(), result_captures.clone())
            }
            _ => Self::default(),
        }
    }

    pub fn extend(&mut self, other: &Self) {
        match (&mut self.loans, &other.loans) {
            (Some(loans), Some(added)) => loans.extend(added),
            (None, _) => self.clone_from(other),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::CaptureSets;
    use crate::ownership::loans::kept_captures::KeptCaptures;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::sorted_set::SortedSet;

    struct SetsFixture;

    impl SetsFixture {
        fn returned() -> LoanId {
            LoanId::Lent(0)
        }

        fn own() -> LoanId {
            LoanId::Lent(1)
        }

        fn plain() -> LoanId {
            LoanId::Lent(2)
        }

        fn sets() -> CaptureSets {
            CaptureSets::new(
                SortedSet::from_iter([Self::returned(), Self::own()]),
                SortedSet::from_iter([Self::returned()]),
            )
        }

        fn kept(sets: &CaptureSets, kept: KeptCaptures) -> Vec<LoanId> {
            [Self::returned(), Self::own(), Self::plain()]
                .into_iter()
                .filter(|loan| sets.keeps(kept, *loan))
                .collect()
        }
    }

    #[test]
    fn a_result_keeps_only_the_captures_its_returned_closures_keep() {
        let sets = SetsFixture::sets();
        assert_eq!(
            SetsFixture::kept(&sets, KeptCaptures::All),
            [
                SetsFixture::returned(),
                SetsFixture::own(),
                SetsFixture::plain()
            ]
        );
        assert_eq!(
            SetsFixture::kept(&sets, KeptCaptures::ResultCaptures),
            [SetsFixture::returned(), SetsFixture::plain()]
        );
        assert_eq!(
            SetsFixture::kept(&sets, KeptCaptures::Nothing),
            [SetsFixture::plain()]
        );
    }

    #[test]
    fn joined_sets_count_the_captures_of_both() {
        let own = CaptureSets::new(
            SortedSet::from_iter([SetsFixture::own()]),
            SortedSet::default(),
        );
        let returned = CaptureSets::new(
            SortedSet::from_iter([SetsFixture::returned()]),
            SortedSet::from_iter([SetsFixture::returned()]),
        );
        let mut joined = CaptureSets::default();
        joined.extend(&own);
        joined.extend(&returned);
        joined.extend(&CaptureSets::default());
        assert_eq!(joined, SetsFixture::sets());
    }

    #[test]
    fn narrowed_sets_count_only_the_captures_still_kept() {
        let sets = SetsFixture::sets();
        assert_eq!(sets.narrowed(KeptCaptures::All), sets);
        assert_eq!(
            SetsFixture::kept(
                &sets.narrowed(KeptCaptures::ResultCaptures),
                KeptCaptures::Nothing
            ),
            [SetsFixture::own(), SetsFixture::plain()]
        );
        assert!(sets.narrowed(KeptCaptures::Nothing).is_empty());
    }
}
