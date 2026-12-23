use std::rc::Rc;

use super::change_id::ChangeId;
use super::layer_change::LayerChange;
use super::layer_steps::LayerSteps;
use super::loan_layer::LoanLayer;
use super::loan_shapes::LoanShapes;

pub struct LayerChanges<'w> {
    shapes: &'w LoanShapes<'w>,
    changed: Vec<ChangedSteps<'w>>,
}

struct ChangedSteps<'w> {
    before: LayerSteps,
    change: Rc<dyn LayerChange + 'w>,
}

impl<'w> LayerChanges<'w> {
    pub fn new(shapes: &'w LoanShapes<'w>) -> Self {
        Self {
            shapes,
            changed: Vec::new(),
        }
    }

    pub fn shapes(&self) -> &'w LoanShapes<'w> {
        self.shapes
    }

    pub fn then(&mut self, before: LayerSteps, change: &Rc<dyn LayerChange + 'w>) -> LayerSteps {
        let id = ChangeId::at(self.changed.len());
        self.changed.push(ChangedSteps {
            before,
            change: Rc::clone(change),
        });
        LayerSteps::after(id)
    }

    pub fn layers(&self, steps: LayerSteps, layer: LoanLayer) -> Vec<LoanLayer> {
        let Some(id) = steps.change() else {
            return steps.shifted(layer).into_iter().collect();
        };
        let changed = &self.changed[id.index()];
        self.layers(changed.before, layer)
            .into_iter()
            .flat_map(|before| changed.change.change(before, self.shapes))
            .filter_map(|layer| steps.shifted(layer))
            .collect()
    }
}
