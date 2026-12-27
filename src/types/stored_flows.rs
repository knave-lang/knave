use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;

#[derive(Clone, Default, PartialEq, Eq)]
pub struct StoredFlows {
    pub values: FxHashSet<BindingId>,
    pub targets: FxHashSet<BindingId>,
    pub crossed_references: FxHashMap<BindingId, usize>,
}

impl StoredFlows {
    pub fn extend(&mut self, other: StoredFlows) {
        self.values.extend(other.values);
        self.targets.extend(other.targets);
        for (target, crossed) in other.crossed_references {
            let fewest = self.crossed_references.entry(target).or_insert(crossed);
            *fewest = crossed.min(*fewest);
        }
    }
}
