use std::rc::Rc;

use super::held_value::HeldValue;
use super::holdings::{HeldParts, Holdings};
use super::layer_change::LayerChange;
use super::layer_changes::LayerChanges;
use super::layer_steps::LayerSteps;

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
        let shapes = changes.shapes();
        let change: Rc<dyn LayerChange + 'w> = Rc::new(change);
        let loans = held
            .loans()
            .flat_map(|(layer, loan)| {
                let changed = change.change(layer, shapes);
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
        Holdings::from(HeldParts {
            loans,
            values,
            captures: held.captures().clone(),
        })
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
