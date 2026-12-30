mod generic_stores;

use rustc_hash::FxHashSet;

use super::crossed_references::CrossedReferences;
use super::store::{Store, StoredPart};
use crate::core::BindingId;
use crate::types::{StoredFlows, TypedLambda};

pub(super) use generic_stores::GenericStores;

#[derive(Default)]
pub struct DefinitionStores {
    pub flows: StoredFlows,
    pub(super) positions: Vec<Store>,
    pub(super) generic: Vec<Store>,
}

impl DefinitionStores {
    pub(super) fn new(flows: StoredFlows, lambda: &TypedLambda) -> Self {
        Self {
            positions: Self::positions(&flows, lambda),
            generic: GenericStores::of(lambda).positions(),
            flows,
        }
    }

    fn positions(flows: &StoredFlows, lambda: &TypedLambda) -> Vec<Store> {
        let whole = Self::parts(lambda, flows.values(), StoredPart::Whole);
        let keys = Self::parts(
            lambda,
            flows.looked_up_keys(),
            StoredPart::BeneathItsReference,
        );
        let values: Vec<(usize, StoredPart)> = whole.chain(keys).collect();
        (lambda.params.iter().enumerate())
            .filter_map(|(target, param)| {
                let crossed = (flows.crossed_references_by_target()).get(&param.binding)?;
                Some((target, *crossed, CrossedReferences::leading(&param.ty)))
            })
            .flat_map(|(target, crossed_references, leading_references)| {
                (values.iter())
                    .filter(move |(value, _)| *value != target)
                    .map(move |(value, part)| Store {
                        target,
                        value: *value,
                        part: *part,
                        crossed_references,
                        leading_references,
                    })
            })
            .collect()
    }

    fn parts(
        lambda: &TypedLambda,
        bindings: &FxHashSet<BindingId>,
        part: StoredPart,
    ) -> impl Iterator<Item = (usize, StoredPart)> {
        (lambda.params.iter().enumerate())
            .filter(|(_, param)| bindings.contains(&param.binding))
            .map(move |(position, _)| (position, part))
    }
}
