use rustc_hash::{FxHashMap, FxHashSet};

use super::Regions;
use crate::core::BindingId;
use crate::types::passing::{ParameterRole, Parameterized};

#[derive(Clone, Default, PartialEq, Eq)]
pub struct StoreTargets {
    crossed_references: FxHashMap<BindingId, usize>,
    tied: FxHashSet<BindingId>,
}

impl StoreTargets {
    pub fn tied(crossed_references: FxHashMap<BindingId, usize>) -> Self {
        Self {
            tied: crossed_references.keys().copied().collect(),
            crossed_references,
        }
    }

    pub fn of_one_rearranged(parameter: BindingId, crossed_references: usize) -> Self {
        Self {
            crossed_references: FxHashMap::from_iter([(parameter, crossed_references)]),
            tied: FxHashSet::default(),
        }
    }

    pub fn recorded(regions: &Regions, lambda: &impl Parameterized) -> Self {
        let crossed_references = regions.crossed_references_by_target(lambda);
        let rearranged = regions.of(ParameterRole::Rearranged, lambda);
        Self {
            tied: (crossed_references.keys().copied())
                .filter(|target| !rearranged.contains(target))
                .collect(),
            crossed_references,
        }
    }

    pub fn crossed_references(&self) -> &FxHashMap<BindingId, usize> {
        &self.crossed_references
    }

    pub fn tied_to_others(&self) -> &FxHashSet<BindingId> {
        &self.tied
    }

    pub fn rearranged(&self) -> FxHashSet<BindingId> {
        (self.crossed_references.keys().copied())
            .filter(|target| !self.tied.contains(target))
            .collect()
    }

    pub fn extend(&mut self, other: Self) {
        self.tied.extend(other.tied);
        for (target, crossed) in other.crossed_references {
            let fewest = (self.crossed_references.entry(target)).or_insert(crossed);
            *fewest = crossed.min(*fewest);
        }
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::{FxHashMap, FxHashSet};

    use super::StoreTargets;
    use crate::core::BindingId;

    struct TargetsFixture;

    impl TargetsFixture {
        fn tied(references: &[(u32, usize)]) -> StoreTargets {
            StoreTargets::tied(Self::by_target(references))
        }

        fn by_target(references: &[(u32, usize)]) -> FxHashMap<BindingId, usize> {
            (references.iter())
                .map(|(target, crossed)| (BindingId::from_index(*target), *crossed))
                .collect()
        }

        fn merged(first: &[(u32, usize)], second: &[(u32, usize)]) -> FxHashMap<BindingId, usize> {
            let mut merged = Self::tied(first);
            merged.extend(Self::tied(second));
            merged.crossed_references().clone()
        }
    }

    #[test]
    fn a_target_of_two_merged_stores_keeps_the_smaller_count_of_crossed_references() {
        let smaller = TargetsFixture::by_target(&[(1, 1)]);
        assert_eq!(TargetsFixture::merged(&[(1, 1)], &[(1, 2)]), smaller);
        assert_eq!(TargetsFixture::merged(&[(1, 2)], &[(1, 1)]), smaller);
    }

    #[test]
    fn a_target_of_one_merged_store_keeps_its_count_of_crossed_references() {
        assert_eq!(
            TargetsFixture::merged(&[(1, 2)], &[(2, 0)]),
            TargetsFixture::by_target(&[(1, 2), (2, 0)])
        );
    }

    #[test]
    fn a_target_that_also_stores_another_parameter_is_not_rearranged() {
        let rearranged = BindingId::from_index(1);
        let mut targets = StoreTargets::of_one_rearranged(rearranged, 1);
        assert_eq!(targets.rearranged(), FxHashSet::from_iter([rearranged]));
        targets.extend(TargetsFixture::tied(&[(1, 1)]));
        assert!(targets.rearranged().is_empty());
    }
}
