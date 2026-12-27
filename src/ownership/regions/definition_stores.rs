use rustc_hash::FxHashSet;

use super::generic_stores::GenericStores;
use super::stored_arguments::Store;
use crate::core::BindingId;
use crate::types::{StoredFlows, TypedLambda};

#[derive(Default)]
pub struct DefinitionStores {
    pub flows: StoredFlows,
    pub(super) positions: Vec<Store>,
    pub(super) changed: Vec<usize>,
}

impl DefinitionStores {
    pub(super) fn new(flows: StoredFlows, lambda: &TypedLambda) -> Self {
        let mut positions = GenericStores::of(lambda).positions();
        positions.extend(Self::positions(&flows, lambda));
        let changed = Self::marked(lambda, &flows.targets);
        Self {
            flows,
            positions,
            changed,
        }
    }

    fn positions(flows: &StoredFlows, lambda: &TypedLambda) -> Vec<Store> {
        let values = Self::marked(lambda, &flows.values);
        Self::marked(lambda, &flows.targets)
            .into_iter()
            .flat_map(|target| {
                values
                    .iter()
                    .filter(move |value| **value != target)
                    .map(move |value| Store {
                        target,
                        value: *value,
                    })
            })
            .collect()
    }

    fn marked(lambda: &TypedLambda, bindings: &FxHashSet<BindingId>) -> Vec<usize> {
        lambda
            .params
            .iter()
            .enumerate()
            .filter(|(_, param)| bindings.contains(&param.binding))
            .map(|(position, _)| position)
            .collect()
    }
}
