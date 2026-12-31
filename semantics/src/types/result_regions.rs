use rustc_hash::{FxHashMap, FxHashSet};

use super::passing::ParameterRole;
use super::passing::Parameterized;
use super::regions::Regions;
use crate::core::BindingId;

pub struct ResultRegions<'r, L> {
    regions: &'r Regions,
    lambda: &'r L,
}

impl<'r, L: Parameterized> ResultRegions<'r, L> {
    pub fn of(regions: &'r Regions, lambda: &'r L) -> Self {
        Self { regions, lambda }
    }

    pub fn kept(&self) -> FxHashSet<BindingId> {
        self.union_of(&[
            ParameterRole::HeldByResult,
            ParameterRole::FlowsThroughSharedArguments,
        ])
    }

    pub fn sharing(&self) -> FxHashSet<BindingId> {
        let mut sharing = self.union_of(&[
            ParameterRole::FlowsToResult,
            ParameterRole::StoredValue,
            ParameterRole::LookedUpKey,
            ParameterRole::Reassigned,
        ]);
        sharing.extend(self.crossed_references_by_target().into_keys());
        sharing
    }

    pub fn reassigned(&self) -> FxHashSet<BindingId> {
        self.role(ParameterRole::Reassigned)
    }

    pub fn untied_references(&self) -> FxHashMap<BindingId, usize> {
        let keys = (self.role(ParameterRole::LookedUpKey).into_iter()).map(|key| (key, 1));
        let content_lenders = self.role(ParameterRole::LendsContentAlone);
        let lent = self.lent_whole(&content_lenders);
        let targets = (self.crossed_references_by_target().into_iter())
            .filter(|(target, crossed)| !lent.contains(target) && *crossed > 0);
        keys.chain(content_lenders.into_iter().map(|lender| (lender, 1)))
            .chain(targets)
            .collect()
    }

    fn lent_whole(&self, content_lenders: &FxHashSet<BindingId>) -> FxHashSet<BindingId> {
        let mut lent = self.role(ParameterRole::FlowsToResult);
        lent.retain(|lender| !content_lenders.contains(lender));
        lent
    }

    fn crossed_references_by_target(&self) -> FxHashMap<BindingId, usize> {
        self.regions.crossed_references_by_target(self.lambda)
    }

    pub fn lending_positions(&self) -> Vec<usize> {
        let left_out = self.role(ParameterRole::LeftOutOfResult);
        self.lambda
            .parameter_bindings()
            .enumerate()
            .filter(|(_, binding)| !left_out.contains(binding))
            .map(|(position, _)| position)
            .collect()
    }

    fn union_of(&self, roles: &[ParameterRole]) -> FxHashSet<BindingId> {
        roles.iter().flat_map(|role| self.role(*role)).collect()
    }

    fn role(&self, role: ParameterRole) -> FxHashSet<BindingId> {
        self.regions.of(role, self.lambda)
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::{FxHashMap, FxHashSet};

    use super::{ParameterRole, Parameterized, Regions, ResultRegions};
    use crate::core::BindingId;

    struct Parameters(Vec<BindingId>);

    impl Parameterized for Parameters {
        fn parameter_bindings(&self) -> impl Iterator<Item = BindingId> + Clone + '_ {
            self.0.iter().copied()
        }
    }

    #[test]
    fn a_parameter_kept_through_a_shared_argument_is_kept_by_the_result() {
        let shared = BindingId::from_index(1);
        let held = BindingId::from_index(2);
        let lambda = Parameters(vec![shared, held, BindingId::from_index(3)]);
        let mut regions = Regions::default();
        regions.record(
            ParameterRole::FlowsThroughSharedArguments,
            &lambda,
            FxHashSet::from_iter([shared]),
        );
        regions.record(
            ParameterRole::HeldByResult,
            &lambda,
            FxHashSet::from_iter([held]),
        );
        assert_eq!(
            ResultRegions::of(&regions, &lambda).kept(),
            FxHashSet::from_iter([shared, held])
        );
    }

    #[test]
    fn a_parameter_the_result_leaves_out_is_not_a_lending_position() {
        let left_out = BindingId::from_index(2);
        let lambda = Parameters(vec![
            BindingId::from_index(1),
            left_out,
            BindingId::from_index(3),
        ]);
        let mut regions = Regions::default();
        regions.record(
            ParameterRole::LeftOutOfResult,
            &lambda,
            FxHashSet::from_iter([left_out]),
        );
        assert_eq!(
            ResultRegions::of(&regions, &lambda).lending_positions(),
            vec![0, 2]
        );
    }

    #[test]
    fn a_target_that_only_stores_shares_the_lifetime_of_the_result() {
        let stored = BindingId::from_index(2);
        let flowing = BindingId::from_index(3);
        let lambda = Parameters(vec![BindingId::from_index(1), stored, flowing]);
        let mut regions = Regions::default();
        for (role, parameters) in [
            (ParameterRole::FlowsToResult, vec![flowing]),
            (ParameterRole::LendsContentAlone, vec![]),
            (ParameterRole::StoredValue, vec![]),
            (ParameterRole::LookedUpKey, vec![]),
            (ParameterRole::Reassigned, vec![]),
        ] {
            regions.record(role, &lambda, FxHashSet::from_iter(parameters));
        }
        regions.record_store_targets(&lambda, &FxHashMap::from_iter([(stored, 2), (flowing, 1)]));
        let result = ResultRegions::of(&regions, &lambda);
        let sharing = lambda.positions_of(&result.sharing());
        let untied = result.untied_references();
        assert_eq!(sharing, FxHashSet::from_iter([1, 2]));
        assert_eq!(untied, FxHashMap::from_iter([(stored, 2)]));
    }

    #[test]
    fn a_parameter_that_lends_only_its_content_leaves_its_reference_untied() {
        let whole = BindingId::from_index(1);
        let content = BindingId::from_index(2);
        let lambda = Parameters(vec![whole, content]);
        let mut regions = Regions::default();
        for (role, parameters) in [
            (ParameterRole::FlowsToResult, vec![whole, content]),
            (ParameterRole::LendsContentAlone, vec![content]),
            (ParameterRole::LookedUpKey, vec![]),
        ] {
            regions.record(role, &lambda, FxHashSet::from_iter(parameters));
        }
        regions.record_store_targets(&lambda, &FxHashMap::from_iter([(whole, 1), (content, 1)]));
        let untied = ResultRegions::of(&regions, &lambda).untied_references();
        assert_eq!(untied, FxHashMap::from_iter([(content, 1)]));
    }
}
