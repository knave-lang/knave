use std::rc::Rc;

use super::Holdings;
use crate::ownership::loans::held_value::HeldValue;
use crate::ownership::loans::layer_change::LayerChange;
use crate::ownership::loans::layer_changes::LayerChanges;
use crate::ownership::loans::layer_steps::LayerSteps;

pub struct ChangedHoldings<'c, 'w> {
    held: Holdings,
    changes: &'c mut LayerChanges<'w>,
}

impl<'c, 'w> ChangedHoldings<'c, 'w> {
    pub fn new(held: Holdings, changes: &'c mut LayerChanges<'w>) -> Self {
        Self { held, changes }
    }

    pub fn by(self, change: impl LayerChange + 'w) -> Holdings {
        let Self { held, changes } = self;
        if held == Holdings::default() {
            return held;
        }
        let shapes = changes.shapes();
        let change: Rc<dyn LayerChange + 'w> = Rc::new(change);
        let loans = held
            .loans()
            .flat_map(|(layer, loan)| {
                let changed = change.changed(layer, shapes);
                changed.into_iter().map(move |layer| (layer, loan))
            })
            .collect();
        let values = Self::grouped_by_unstepped_value(&held)
            .chunk_by(|value, next| Self::unstepped(value) == Self::unstepped(next))
            .map(|group| {
                let before = group.iter().map(HeldValue::steps).collect();
                group[0].stepping(changes.then(before, &change))
            })
            .collect();
        Holdings {
            loans,
            values,
            captures: held.captures,
        }
    }

    fn grouped_by_unstepped_value(held: &Holdings) -> Vec<HeldValue> {
        let mut values: Vec<HeldValue> = held.values().collect();
        values.sort_by_key(Self::unstepped);
        values
    }

    fn unstepped(value: &HeldValue) -> HeldValue {
        value.stepping(LayerSteps::NONE)
    }
}

#[cfg(test)]
mod tests {
    use super::ChangedHoldings;
    use crate::core::BindingId;
    use crate::ownership::loans::held_value::HeldValue;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::kept_captures::KeptCaptures;
    use crate::ownership::loans::layer_change::LayerChange;
    use crate::ownership::loans::layer_changes::LayerChanges;
    use crate::ownership::loans::loan_layer::LoanLayer;
    use crate::ownership::loans::loan_shapes::LoanShapes;
    use crate::types::TypedSource;

    struct SameLayer;

    impl LayerChange for SameLayer {
        fn change(&self, layer: LoanLayer, _: &LoanShapes<'_>) -> Vec<LoanLayer> {
            vec![layer]
        }
    }

    #[test]
    fn a_change_joins_the_steps_of_a_value_that_keeps_the_same_loans() {
        let program = TypedSource::expand("(defn main () (println 1))").typed();
        let shapes = LoanShapes::new(&program);
        let mut changes = LayerChanges::new(&shapes);
        let whole = Holdings::from(HeldValue::of(BindingId::from_index(1)));
        let narrowed = whole.clone().narrowed(KeptCaptures::Nothing);
        let source = whole.merged(narrowed);
        let stepped = ChangedHoldings::new(source.clone(), &mut changes).by(SameLayer);
        let held = source.merged(stepped);
        assert_eq!(held.values().count(), 4);
        let changed = ChangedHoldings::new(held, &mut changes).by(SameLayer);
        assert_eq!(changed.values().count(), 2);
    }
}
