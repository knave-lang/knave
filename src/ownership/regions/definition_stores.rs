use rustc_hash::FxHashSet;

use super::crossed_references::CrossedReferences;
use super::store::{Store, StoredPart};
use super::stored_arguments::StoredArguments;
use crate::core::BindingId;
use crate::types::{ParameterRole, Parameterized, Regions, StoreTargets, StoredFlows, TypedLambda};

#[derive(Default)]
pub struct DefinitionStores {
    pub flows: StoredFlows,
    pub(super) positions: Vec<Store>,
    pub(super) changed: Vec<Store>,
}

impl DefinitionStores {
    pub(super) fn new(flows: StoredFlows, lambda: &TypedLambda) -> Self {
        let changed = Self::changed(&flows, lambda);
        let mut positions = Self::positions(&flows, lambda, &changed);
        Store::complete(
            &mut positions,
            StoredArguments::of_lambda(lambda).of_generic_values(),
        );
        Self {
            flows,
            positions,
            changed,
        }
    }

    pub(super) fn recorded(regions: &Regions, lambda: &TypedLambda) -> Self {
        let flows = StoredFlows::new(
            regions.of(ParameterRole::StoredValue, lambda),
            regions.of(ParameterRole::LookedUpKey, lambda),
            StoreTargets::recorded(regions, lambda),
        );
        Self::new(flows, lambda)
    }

    fn changed(flows: &StoredFlows, lambda: &TypedLambda) -> Vec<Store> {
        let crossed_references = flows.targets().crossed_references();
        (lambda.params.iter().enumerate())
            .filter_map(|(target, param)| {
                let crossed = crossed_references.get(&param.binding)?;
                Some(Store {
                    target,
                    value: target,
                    part: StoredPart::Whole,
                    crossed_references: *crossed,
                    leading_references: CrossedReferences::leading(&param.ty),
                })
            })
            .collect()
    }

    fn positions(flows: &StoredFlows, lambda: &TypedLambda, changed: &[Store]) -> Vec<Store> {
        let whole = Self::parts(lambda, flows.values(), StoredPart::Whole);
        let keys = Self::parts(
            lambda,
            flows.looked_up_keys(),
            StoredPart::BeneathItsReference,
        );
        let values: Vec<(usize, StoredPart)> = whole.chain(keys).collect();
        let tied = lambda.positions_of(flows.targets().tied_to_others());
        (changed.iter())
            .filter(|change| tied.contains(&change.target))
            .flat_map(|change| {
                (values.iter())
                    .filter(|(value, _)| *value != change.target)
                    .map(|(value, part)| Store {
                        value: *value,
                        part: *part,
                        ..change.clone()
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
