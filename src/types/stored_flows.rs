use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;

#[derive(Clone, Default, PartialEq, Eq)]
pub struct StoredFlows {
    pub values: FxHashSet<BindingId>,
    pub looked_up_keys: FxHashSet<BindingId>,
    pub targets: FxHashSet<BindingId>,
    pub crossed_references: FxHashMap<BindingId, usize>,
}

impl StoredFlows {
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
        self.targets.extend(other.targets);
        for (target, crossed) in other.crossed_references {
            let fewest = self.crossed_references.entry(target).or_insert(crossed);
            *fewest = crossed.min(*fewest);
        }
    }
}
