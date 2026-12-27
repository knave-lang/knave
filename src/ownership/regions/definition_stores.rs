use rustc_hash::FxHashSet;

use super::crossed_references::CrossedReferences;
use super::store::Store;
use crate::core::BindingId;
use crate::types::{StoredFlows, TypedLambda};

#[derive(Default)]
pub struct DefinitionStores {
    pub flows: StoredFlows,
    pub(super) positions: Vec<Store>,
}

impl DefinitionStores {
    pub(super) fn new(flows: StoredFlows, lambda: &TypedLambda) -> Self {
        let positions = Self::positions(&flows, lambda);
        Self { flows, positions }
    }

    fn positions(flows: &StoredFlows, lambda: &TypedLambda) -> Vec<Store> {
        let values = Self::marked(lambda, &flows.values);
        (lambda.params.iter().enumerate())
            .filter_map(|(target, param)| {
                let crossed = flows.crossed_references.get(&param.binding)?;
                Some((target, *crossed, CrossedReferences::leading(&param.ty)))
            })
            .flat_map(|(target, crossed_references, leading_references)| {
                (values.iter())
                    .filter(move |value| **value != target)
                    .map(move |value| Store {
                        target,
                        value: *value,
                        crossed_references,
                        leading_references,
                    })
            })
            .collect()
    }

    fn marked(lambda: &TypedLambda, bindings: &FxHashSet<BindingId>) -> Vec<usize> {
        (lambda.params.iter().enumerate())
            .filter(|(_, param)| bindings.contains(&param.binding))
            .map(|(position, _)| position)
            .collect()
    }
}
