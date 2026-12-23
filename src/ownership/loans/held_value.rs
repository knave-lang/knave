use std::rc::Rc;

use super::capture_sets::CaptureSets;
use super::kept_captures::KeptCaptures;
use super::layer_change::LayerChange;
use super::layer_changes::LayerChanges;
use super::layer_steps::LayerSteps;
use super::loan_id::LoanId;
use crate::core::BindingId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HeldValue {
    binding: BindingId,
    steps: LayerSteps,
    kept_captures: KeptCaptures,
    only_of_places: bool,
}

impl HeldValue {
    pub fn of(binding: BindingId) -> Self {
        Self {
            binding,
            steps: LayerSteps::default(),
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

    pub fn shifted(self, offset: isize) -> Self {
        Self {
            steps: self.steps.then_shifted(offset),
            ..self
        }
    }

    pub fn changed_by<'w>(
        self,
        change: &Rc<dyn LayerChange + 'w>,
        changes: &mut LayerChanges<'w>,
    ) -> Self {
        Self {
            steps: changes.then(self.steps, change),
            ..self
        }
    }

    pub fn steps_kept(&self, loan: LoanId, captures: &CaptureSets) -> Option<LayerSteps> {
        let is_kept = captures.keeps(self.kept_captures, loan)
            && !(self.only_of_places && loan.lends_a_temporary());
        is_kept.then_some(self.steps)
    }
}

#[cfg(test)]
mod tests {
    use super::HeldValue;
    use crate::core::BindingId;
    use crate::ownership::loans::capture_sets::CaptureSets;
    use crate::ownership::loans::loan_depth::LoanDepth;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::loan_layer::LoanLayer;

    struct ValueFixture;

    impl ValueFixture {
        fn value() -> HeldValue {
            HeldValue::of(BindingId::from_index(1))
        }

        fn layer(value: HeldValue, layer: LoanLayer) -> Option<LoanLayer> {
            value
                .steps_kept(LoanId::new(0), &CaptureSets::default())?
                .shifted(layer)
        }
    }

    #[test]
    fn a_value_held_within_places_each_layer_one_deeper_and_its_referent_one_higher() {
        let within = ValueFixture::value().shifted(1);
        let referent = ValueFixture::value().shifted(-1);
        let second = LoanLayer::from(LoanDepth::at(1));
        assert_eq!(ValueFixture::layer(within, LoanLayer::TOP), Some(second));
        assert_eq!(ValueFixture::layer(referent, second), Some(LoanLayer::TOP));
        assert_eq!(ValueFixture::layer(referent, LoanLayer::TOP), None);
    }

    #[test]
    fn a_value_held_of_places_leaves_out_the_loan_of_a_temporary() {
        let of_places = ValueFixture::value().of_places();
        let captures = CaptureSets::default();
        let temporary = LoanId::of_temporary(0);
        assert!(of_places.steps_kept(LoanId::new(0), &captures).is_some());
        assert!(of_places.steps_kept(temporary, &captures).is_none());
    }
}
