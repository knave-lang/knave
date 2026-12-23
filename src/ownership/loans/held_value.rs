use super::capture_sets::CaptureSets;
use super::kept_captures::KeptCaptures;
use super::loan_depth::LoanDepth;
use super::loan_id::LoanId;
use crate::core::BindingId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HeldValue {
    binding: BindingId,
    depth: isize,
    kept_captures: KeptCaptures,
    only_of_places: bool,
}

impl HeldValue {
    pub fn of(binding: BindingId) -> Self {
        Self {
            binding,
            depth: 0,
            kept_captures: KeptCaptures::All,
            only_of_places: false,
        }
    }

    pub fn binding(&self) -> BindingId {
        self.binding
    }

    pub fn narrowed(self, kept: KeptCaptures) -> Self {
        Self {
            kept_captures: self.kept_captures.narrowed(kept),
            ..self
        }
    }

    pub fn of_places(self) -> Self {
        Self {
            only_of_places: true,
            ..self
        }
    }

    pub fn within(self) -> Self {
        Self {
            depth: self.depth + 1,
            ..self
        }
    }

    pub fn referent(self) -> Self {
        Self {
            depth: self.depth - 1,
            ..self
        }
    }

    pub fn placed(
        &self,
        (layer, loan): (LoanDepth, LoanId),
        captures: &CaptureSets,
    ) -> Option<(LoanDepth, LoanId)> {
        let is_kept = captures.keeps(self.kept_captures, loan)
            && !(self.only_of_places && loan.lends_a_temporary());
        let placed = layer.shifted(self.depth).filter(|_| is_kept)?;
        Some((placed, loan))
    }
}

#[cfg(test)]
mod tests {
    use super::HeldValue;
    use crate::core::BindingId;
    use crate::ownership::loans::capture_sets::CaptureSets;
    use crate::ownership::loans::loan_depth::LoanDepth;
    use crate::ownership::loans::loan_id::LoanId;

    struct PlacedLoan;

    impl PlacedLoan {
        fn layer(value: HeldValue, layer: LoanDepth) -> Option<LoanDepth> {
            Self::layer_of(value, LoanId::new(0), layer)
        }

        fn layer_of(value: HeldValue, loan: LoanId, layer: LoanDepth) -> Option<LoanDepth> {
            value
                .placed((layer, loan), &CaptureSets::default())
                .map(|(placed, _)| placed)
        }

        fn value() -> HeldValue {
            HeldValue::of(BindingId::from_index(1))
        }
    }

    #[test]
    fn a_value_held_within_places_each_layer_one_deeper_and_its_referent_one_higher() {
        let within = PlacedLoan::value().within();
        let referent = PlacedLoan::value().referent();
        assert_eq!(
            PlacedLoan::layer(within, LoanDepth::TOP),
            Some(LoanDepth::at(1))
        );
        assert_eq!(
            PlacedLoan::layer(referent, LoanDepth::at(1)),
            Some(LoanDepth::TOP)
        );
        assert_eq!(PlacedLoan::layer(referent, LoanDepth::TOP), None);
    }

    #[test]
    fn a_value_held_of_places_leaves_out_the_loan_of_a_temporary() {
        let of_places = PlacedLoan::value().of_places();
        let temporary = LoanId::of_temporary(0);
        assert_eq!(
            PlacedLoan::layer(of_places, LoanDepth::TOP),
            Some(LoanDepth::TOP)
        );
        assert_eq!(
            PlacedLoan::layer_of(of_places, temporary, LoanDepth::TOP),
            None
        );
    }
}
