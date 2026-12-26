use super::loan_depth::LoanDepth;
use super::loan_id::LoanId;
use super::loan_layer::LoanLayer;
use super::sorted_set::SortedSet;

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct LoanLayers {
    loans: SortedSet<(LoanLayer, LoanId)>,
}

impl LoanLayers {
    pub fn insert(&mut self, layer: LoanLayer, loan: LoanId) {
        self.loans.insert((layer, loan));
    }

    pub fn is_empty(&self) -> bool {
        self.loans.is_empty()
    }

    pub fn holds(&self, layer: LoanLayer, loan: LoanId) -> bool {
        self.loans.contains(&(layer, loan))
    }

    pub fn loans(&self) -> impl Iterator<Item = (LoanLayer, LoanId)> + '_ {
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
            .filter_map(|(layer, loan)| {
                let is_outermost = layer.depths().contains(LoanDepth::TOP);
                is_outermost.then_some((LoanLayer::TOP, loan))
            })
            .collect()
    }

    fn shifted(&self, offset: isize) -> Self {
        self.loans()
            .filter_map(|(layer, loan)| Some((layer.shifted(offset)?, loan)))
            .collect()
    }
}

impl Extend<(LoanLayer, LoanId)> for LoanLayers {
    fn extend<T: IntoIterator<Item = (LoanLayer, LoanId)>>(&mut self, loans: T) {
        for (layer, loan) in loans {
            self.insert(layer, loan);
        }
    }
}

impl FromIterator<(LoanLayer, LoanId)> for LoanLayers {
    fn from_iter<T: IntoIterator<Item = (LoanLayer, LoanId)>>(loans: T) -> Self {
        let mut layers = Self::default();
        layers.extend(loans);
        layers
    }
}

#[cfg(test)]
mod tests {
    use super::LoanLayers;
    use crate::ownership::loans::loan_depth::LoanDepth;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::loan_layer::LoanLayer;

    #[test]
    fn a_loan_held_within_moves_one_layer_deeper_and_back_under_its_referent() {
        let top: LoanLayers = [(LoanLayer::TOP, LoanId::new(1))].into_iter().collect();
        let within = top.within();
        assert!(within.holds(LoanLayer::from(LoanDepth::at(1)), LoanId::new(1)));
        assert_eq!(within.referent(), top);
        assert_eq!(top.referent().loans().count(), 0);
    }

    #[test]
    fn a_loan_held_past_the_deepest_layer_is_kept_at_the_deepest() {
        let deepest: LoanLayers = [(LoanLayer::from(LoanDepth::DEEPEST), LoanId::new(1))]
            .into_iter()
            .collect();
        assert_eq!(deepest.within(), deepest);
        assert_eq!(deepest.referent(), deepest);
    }
}
