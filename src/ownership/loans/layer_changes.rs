use std::cell::RefCell;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::change_id::ChangeId;
use super::layer_change::LayerChange;
use super::layer_steps::LayerSteps;
use super::loan_layer::LoanLayer;
use super::loan_shapes::LoanShapes;
use super::sorted_set::SortedSet;

type KnownLayers = FxHashMap<(ChangeId, LoanLayer), Rc<SortedSet<LoanLayer>>>;

pub struct LayerChanges<'w> {
    shapes: &'w LoanShapes<'w>,
    changed: Vec<ChangedSteps<'w>>,
    known: RefCell<KnownLayers>,
}

struct ChangedSteps<'w> {
    before: Vec<LayerSteps>,
    change: Rc<dyn LayerChange + 'w>,
}

impl<'w> LayerChanges<'w> {
    pub fn new(shapes: &'w LoanShapes<'w>) -> Self {
        Self {
            shapes,
            changed: Vec::new(),
            known: RefCell::default(),
        }
    }

    pub fn shapes(&self) -> &'w LoanShapes<'w> {
        self.shapes
    }

    pub fn then(
        &mut self,
        before: Vec<LayerSteps>,
        change: &Rc<dyn LayerChange + 'w>,
    ) -> LayerSteps {
        let id = ChangeId::at(self.changed.len());
        self.changed.push(ChangedSteps {
            before,
            change: Rc::clone(change),
        });
        LayerSteps::after(id)
    }

    pub fn layers(&self, steps: LayerSteps, layer: LoanLayer) -> SortedSet<LoanLayer> {
        match steps.change() {
            Some(id) => self
                .layers_after(id, layer)
                .iter()
                .filter_map(|layer| steps.placed(layer))
                .collect(),
            None => steps.placed(layer).into_iter().collect(),
        }
    }

    fn layers_after(&self, id: ChangeId, layer: LoanLayer) -> Rc<SortedSet<LoanLayer>> {
        if let Some(known) = self.known.borrow().get(&(id, layer)) {
            return Rc::clone(known);
        }
        let layers = Rc::new(self.changed_layers(&self.changed[id.index()], layer));
        self.known
            .borrow_mut()
            .insert((id, layer), Rc::clone(&layers));
        layers
    }

    fn changed_layers(&self, changed: &ChangedSteps<'w>, layer: LoanLayer) -> SortedSet<LoanLayer> {
        let before: SortedSet<LoanLayer> = changed
            .before
            .iter()
            .flat_map(|steps| self.layers(*steps, layer).into_iter())
            .collect();
        before
            .iter()
            .flat_map(|before| changed.change.changed(before, self.shapes))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::LayerChanges;
    use crate::core::BindingId;
    use crate::ownership::loans::changed_holdings::ChangedHoldings;
    use crate::ownership::loans::held_value::HeldValue;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::layer_change::LayerChange;
    use crate::ownership::loans::loan_layer::LoanLayer;
    use crate::ownership::loans::loan_shapes::LoanShapes;
    use crate::types::TypedSource;

    struct CountedChange {
        runs: Rc<Cell<usize>>,
    }

    impl LayerChange for CountedChange {
        fn change(&self, layer: LoanLayer, _: &LoanShapes<'_>) -> Vec<LoanLayer> {
            self.runs.set(self.runs.get() + 1);
            vec![layer, layer]
        }
    }

    #[test]
    fn a_chain_of_steps_that_each_keep_their_source_runs_each_change_once() {
        const STEPS: usize = 12;
        let program = TypedSource::expand("(defn main () (println 1))").typed();
        let shapes = LoanShapes::new(&program);
        let mut changes = LayerChanges::new(&shapes);
        let runs = Rc::new(Cell::new(0));
        let start = Holdings::from(HeldValue::of(BindingId::from_index(1)));
        let held = (0..STEPS).fold(start, |source, _| {
            let change = CountedChange {
                runs: Rc::clone(&runs),
            };
            let items = ChangedHoldings::new(source.clone(), &mut changes).by(change);
            source.merged(items)
        });
        assert_eq!(held.values().count(), STEPS + 1);
        for value in held.values() {
            let layers = changes.layers(value.steps(), LoanLayer::TOP);
            assert_eq!(layers.iter().collect::<Vec<_>>(), [LoanLayer::TOP]);
        }
        assert_eq!(runs.get(), STEPS);
    }
}
