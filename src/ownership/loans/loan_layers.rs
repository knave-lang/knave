use super::held_loan::HeldLoan;
use super::loan_depth::LoanDepth;
use super::part_moves::PartMoves;
use super::sorted_set::SortedSet;

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct LoanLayers {
    loans: SortedSet<HeldLoan>,
}

impl LoanLayers {
    pub const EMPTY: Self = Self {
        loans: SortedSet::EMPTY,
    };

    pub fn insert(&mut self, held: HeldLoan) {
        self.loans.insert(held);
    }

    pub fn holds(&self, held: HeldLoan) -> bool {
        self.loans.contains(&held)
    }

    pub fn loans(&self) -> impl Iterator<Item = HeldLoan> + '_ {
        self.loans.iter()
    }

    pub fn referent(&self) -> Self {
        self.shifted(-1)
    }

    pub fn within(&self) -> Self {
        self.shifted(1)
    }

    pub fn outermost(&self) -> Self {
        self.loans()
            .filter(|held| held.depth == LoanDepth::TOP)
            .collect()
    }

    pub fn moved(&self, moves: &PartMoves) -> Self {
        self.loans().flat_map(|held| held.moved(moves)).collect()
    }

    fn shifted(&self, offset: isize) -> Self {
        self.loans()
            .filter_map(|held| held.shifted(offset))
            .collect()
    }
}

impl Extend<HeldLoan> for LoanLayers {
    fn extend<T: IntoIterator<Item = HeldLoan>>(&mut self, loans: T) {
        for held in loans {
            self.insert(held);
        }
    }
}

impl FromIterator<HeldLoan> for LoanLayers {
    fn from_iter<T: IntoIterator<Item = HeldLoan>>(loans: T) -> Self {
        let mut layers = Self::default();
        layers.extend(loans);
        layers
    }
}

#[cfg(test)]
mod tests {
    use super::LoanLayers;
    use crate::ownership::loans::held_loan::HeldLoan;
    use crate::ownership::loans::loan_depth::LoanDepth;
    use crate::ownership::loans::loan_hold::LoanHold;
    use crate::ownership::loans::loan_id::LoanId;

    struct LayersFixture;

    impl LayersFixture {
        fn at(depth: LoanDepth) -> HeldLoan {
            HeldLoan {
                hold: LoanHold::Outright,
                depth,
                ..HeldLoan::from(LoanId::new(1))
            }
        }
    }

    #[test]
    fn a_loan_held_within_moves_one_layer_deeper_and_back_under_its_referent() {
        let top: LoanLayers = [LayersFixture::at(LoanDepth::TOP)].into_iter().collect();
        let within = top.within();
        assert!(within.holds(LayersFixture::at(LoanDepth::at(1))));
        assert_eq!(within.referent(), top);
        assert_eq!(top.referent().loans().count(), 0);
    }

    #[test]
    fn a_loan_held_past_the_deepest_layer_is_kept_at_the_deepest() {
        let deepest: LoanLayers = [LayersFixture::at(LoanDepth::DEEPEST)]
            .into_iter()
            .collect();
        assert_eq!(deepest.within(), deepest);
        assert_eq!(deepest.referent(), deepest);
    }
}
