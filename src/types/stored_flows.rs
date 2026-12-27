use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;

#[derive(Clone, Default, PartialEq, Eq)]
pub struct StoredFlows {
    values: FxHashSet<BindingId>,
    looked_up_keys: FxHashSet<BindingId>,
    crossed_references_by_target: FxHashMap<BindingId, usize>,
}

impl StoredFlows {
    pub fn new(
        values: FxHashSet<BindingId>,
        looked_up_keys: FxHashSet<BindingId>,
        crossed_references_by_target: FxHashMap<BindingId, usize>,
    ) -> Self {
        Self {
            values,
            looked_up_keys,
            crossed_references_by_target,
        }
    }

    pub fn values(&self) -> &FxHashSet<BindingId> {
        &self.values
    }

    pub fn looked_up_keys(&self) -> &FxHashSet<BindingId> {
        &self.looked_up_keys
    }

    pub fn crossed_references_by_target(&self) -> &FxHashMap<BindingId, usize> {
        &self.crossed_references_by_target
    }

    pub fn tied_values(&self) -> FxHashSet<BindingId> {
        self.values.union(&self.looked_up_keys).copied().collect()
    }

    pub fn tying_whole(mut self, parameters: &FxHashSet<BindingId>) -> Self {
        let (whole, beneath) = (self.looked_up_keys.into_iter())
            .partition(|key| parameters.contains(key) || self.values.contains(key));
        self.looked_up_keys = beneath;
        self.values.extend::<FxHashSet<BindingId>>(whole);
        self
    }

    pub fn extend(&mut self, other: StoredFlows) {
        self.values.extend(other.values);
        self.looked_up_keys.extend(other.looked_up_keys);
        for (target, crossed) in other.crossed_references_by_target {
            let fewest = (self.crossed_references_by_target.entry(target)).or_insert(crossed);
            *fewest = crossed.min(*fewest);
        }
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::{FxHashMap, FxHashSet};

    use super::StoredFlows;
    use crate::core::BindingId;

    struct Targets;

    impl Targets {
        fn crossing(references: &[(u32, usize)]) -> StoredFlows {
            let by_target = (references.iter())
                .map(|(target, crossed)| (BindingId::from_index(*target), *crossed))
                .collect();
            StoredFlows::new(FxHashSet::default(), FxHashSet::default(), by_target)
        }

        fn merged(first: &[(u32, usize)], second: &[(u32, usize)]) -> FxHashMap<BindingId, usize> {
            let mut merged = Self::crossing(first);
            merged.extend(Self::crossing(second));
            merged.crossed_references_by_target().clone()
        }
    }

    #[test]
    fn a_target_of_two_merged_flows_keeps_the_smaller_count_of_crossed_references() {
        let smaller = FxHashMap::from_iter([(BindingId::from_index(1), 1)]);
        assert_eq!(Targets::merged(&[(1, 1)], &[(1, 2)]), smaller);
        assert_eq!(Targets::merged(&[(1, 2)], &[(1, 1)]), smaller);
    }

    #[test]
    fn a_target_of_one_merged_flow_keeps_its_count_of_crossed_references() {
        assert_eq!(
            Targets::merged(&[(1, 2)], &[(2, 0)]),
            FxHashMap::from_iter([(BindingId::from_index(1), 2), (BindingId::from_index(2), 0)])
        );
    }
}
