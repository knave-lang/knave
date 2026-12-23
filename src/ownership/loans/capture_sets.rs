use super::kept_captures::KeptCaptures;
use super::loan_id::LoanId;
use super::sorted_set::SortedSet;

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct CaptureSets {
    all: SortedSet<LoanId>,
    result_captures: SortedSet<LoanId>,
    computing: SortedSet<LoanId>,
}

impl CaptureSets {
    pub fn new(all: SortedSet<LoanId>, result_captures: SortedSet<LoanId>) -> Self {
        Self {
            all,
            result_captures,
            computing: SortedSet::default(),
        }
    }

    pub fn only_compute(&mut self, loans: impl IntoIterator<Item = LoanId>) {
        self.computing.extend(loans);
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty() && self.computing.is_empty()
    }

    pub fn keeps(&self, kept: KeptCaptures, loan: LoanId) -> bool {
        match kept {
            KeptCaptures::All => true,
            KeptCaptures::Items => !self.computing.contains(&loan),
            KeptCaptures::ResultCaptures => {
                !self.all.contains(&loan) || self.result_captures.contains(&loan)
            }
            KeptCaptures::Nothing => !self.all.contains(&loan),
        }
    }

    pub fn narrowed(&self, kept: KeptCaptures) -> Self {
        match kept {
            KeptCaptures::All | KeptCaptures::Items => self.clone(),
            KeptCaptures::ResultCaptures => Self {
                all: self.result_captures.clone(),
                ..self.clone()
            },
            KeptCaptures::Nothing => Self::default(),
        }
    }

    pub fn extend(&mut self, other: &Self) {
        if other.is_empty() {
            return;
        }
        self.all.extend(other.all.iter());
        self.result_captures.extend(other.result_captures.iter());
        self.computing.extend(other.computing.iter());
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
