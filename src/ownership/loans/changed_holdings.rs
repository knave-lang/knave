use std::rc::Rc;

use super::holdings::{HeldParts, Holdings};
use super::layer_change::LayerChange;
use super::layer_changes::LayerChanges;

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
        let values = held
            .values()
            .map(|value| value.stepping(changes.then(value.steps(), &change)))
            .collect();
        Holdings::from(HeldParts {
            loans,
            values,
            captures: held.captures().clone(),
        })
    }
}
