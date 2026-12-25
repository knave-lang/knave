use super::kept_captures::KeptCaptures;
use super::loan_id::LoanId;
use super::sorted_set::SortedSet;

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct CaptureSets {
    captured: Option<Box<CapturedLoans>>,
}

#[derive(Clone, Default, Debug, PartialEq, Eq)]
struct CapturedLoans {
    all: SortedSet<LoanId>,
    result_captures: SortedSet<LoanId>,
}

impl CaptureSets {
    pub const EMPTY: Self = Self { captured: None };

    pub fn new(all: SortedSet<LoanId>, result_captures: SortedSet<LoanId>) -> Self {
        Self::from(CapturedLoans {
            all,
            result_captures,
        })
    }

    pub fn is_empty(&self) -> bool {
        self.captured.is_none()
    }

    pub fn keeps(&self, kept: KeptCaptures, loan: LoanId) -> bool {
        (self.captured.as_ref()).is_none_or(|captured| captured.keeps(kept, loan))
    }

    pub fn narrowed(&self, kept: KeptCaptures) -> Self {
        (self.captured.as_ref()).map_or_else(Self::default, |captured| captured.narrowed(kept))
    }

    pub fn extend(&mut self, other: &Self) {
        if let Some(added) = &other.captured {
            self.captured.get_or_insert_default().extend(added);
        }
    }
}

impl From<CapturedLoans> for CaptureSets {
    fn from(captured: CapturedLoans) -> Self {
        Self {
            captured: (!captured.is_empty()).then(|| Box::new(captured)),
        }
    }
}

impl CapturedLoans {
    fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    fn keeps(&self, kept: KeptCaptures, loan: LoanId) -> bool {
        match kept {
            KeptCaptures::All | KeptCaptures::Items => true,
            KeptCaptures::ResultCaptures => {
                !self.all.contains(&loan) || self.result_captures.contains(&loan)
            }
            KeptCaptures::Nothing => !self.all.contains(&loan),
        }
    }

    fn narrowed(&self, kept: KeptCaptures) -> CaptureSets {
        match kept {
            KeptCaptures::All | KeptCaptures::Items => CaptureSets::from(self.clone()),
            KeptCaptures::ResultCaptures => CaptureSets::from(Self {
                all: self.result_captures.clone(),
                result_captures: self.result_captures.clone(),
            }),
            KeptCaptures::Nothing => CaptureSets::default(),
        }
    }

    fn extend(&mut self, other: &Self) {
        self.all.extend(other.all.iter());
        self.result_captures.extend(other.result_captures.iter());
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
