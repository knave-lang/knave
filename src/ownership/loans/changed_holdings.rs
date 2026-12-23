use std::collections::BTreeMap;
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
        let values = Self::steps_by_value(&held)
            .into_iter()
            .map(|(value, steps)| value.stepping(changes.then(steps, &change)))
            .collect();
        Holdings::from(HeldParts {
            loans,
            values,
            captures: held.captures().clone(),
        })
    }

    fn steps_by_value(held: &Holdings) -> BTreeMap<HeldValue, Vec<LayerSteps>> {
        let mut steps: BTreeMap<HeldValue, Vec<LayerSteps>> = BTreeMap::new();
        for value in held.values() {
            let unchanged = value.stepping(LayerSteps::NONE);
            steps.entry(unchanged).or_default().push(value.steps());
        }
        steps
    }
}
