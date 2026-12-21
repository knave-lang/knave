use std::collections::BTreeSet;

use super::kept_captures::KeptCaptures;
use super::loan_id::LoanId;

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct CaptureSets {
    all: BTreeSet<LoanId>,
    kept_by_result: BTreeSet<LoanId>,
}

impl CaptureSets {
    pub fn new(all: BTreeSet<LoanId>, kept_by_result: BTreeSet<LoanId>) -> Self {
        Self {
            all,
            kept_by_result,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub fn keeps(&self, kept: KeptCaptures, loan: LoanId) -> bool {
        match kept {
            KeptCaptures::All => true,
            KeptCaptures::KeptByResult => {
                !self.all.contains(&loan) || self.kept_by_result.contains(&loan)
            }
            KeptCaptures::Nothing => !self.all.contains(&loan),
        }
    }

    pub fn narrowed(&self, kept: KeptCaptures) -> Self {
        match kept {
            KeptCaptures::All => self.clone(),
            KeptCaptures::KeptByResult => {
                Self::new(self.kept_by_result.clone(), self.kept_by_result.clone())
            }
            KeptCaptures::Nothing => Self::default(),
        }
    }

    pub fn extend(&mut self, other: &Self) {
        self.all.extend(&other.all);
        self.kept_by_result.extend(&other.kept_by_result);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::CaptureSets;
    use crate::ownership::loans::kept_captures::KeptCaptures;
    use crate::ownership::loans::loan_id::LoanId;

    struct SetsFixture;

    impl SetsFixture {
        fn returned() -> LoanId {
            LoanId::new(0)
        }

        fn own() -> LoanId {
            LoanId::new(1)
        }

        fn plain() -> LoanId {
            LoanId::new(2)
        }

        fn sets() -> CaptureSets {
            CaptureSets::new(
                BTreeSet::from([Self::returned(), Self::own()]),
                BTreeSet::from([Self::returned()]),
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
            SetsFixture::kept(&sets, KeptCaptures::KeptByResult),
            [SetsFixture::returned(), SetsFixture::plain()]
        );
        assert_eq!(
            SetsFixture::kept(&sets, KeptCaptures::Nothing),
            [SetsFixture::plain()]
        );
    }

    #[test]
    fn narrowed_sets_count_only_the_captures_still_kept() {
        let sets = SetsFixture::sets();
        assert_eq!(sets.narrowed(KeptCaptures::All), sets);
        assert_eq!(
            SetsFixture::kept(
                &sets.narrowed(KeptCaptures::KeptByResult),
                KeptCaptures::Nothing
            ),
            [SetsFixture::own(), SetsFixture::plain()]
        );
        assert!(sets.narrowed(KeptCaptures::Nothing).is_empty());
    }
}
