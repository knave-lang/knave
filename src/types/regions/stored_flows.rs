use rustc_hash::FxHashSet;

use super::store_targets::StoreTargets;
use crate::core::BindingId;

#[derive(Clone, Default, PartialEq, Eq)]
pub struct StoredFlows {
    values: FxHashSet<BindingId>,
    looked_up_keys: FxHashSet<BindingId>,
    targets: StoreTargets,
}

impl StoredFlows {
    pub fn new(
        values: FxHashSet<BindingId>,
        looked_up_keys: FxHashSet<BindingId>,
        targets: StoreTargets,
    ) -> Self {
        Self {
            values,
            looked_up_keys,
            targets,
        }
    }

    pub fn values(&self) -> &FxHashSet<BindingId> {
        &self.values
    }

    pub fn looked_up_keys(&self) -> &FxHashSet<BindingId> {
        &self.looked_up_keys
    }

    pub fn targets(&self) -> &StoreTargets {
        &self.targets
    }

    pub fn tied_values(&self) -> FxHashSet<BindingId> {
        let mut tied = self.targets.rearranged();
        tied.extend(&self.values);
        tied.extend(&self.looked_up_keys);
        tied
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
        self.targets.extend(other.targets);
    }
}
