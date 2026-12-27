use std::borrow::Cow;

use rustc_hash::FxHashSet;

use crate::core::BindingId;

#[derive(Clone, Default, PartialEq, Eq)]
pub struct StoredFlows {
    pub values: FxHashSet<BindingId>,
    pub targets: FxHashSet<BindingId>,
}

impl StoredFlows {
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    pub fn with_values(&self, values: FxHashSet<BindingId>) -> Cow<'_, StoredFlows> {
        if values.is_empty() {
            return Cow::Borrowed(self);
        }
        Cow::Owned(StoredFlows {
            values: self.values.union(&values).copied().collect(),
            targets: self.targets.clone(),
        })
    }

    pub fn extend(&mut self, other: StoredFlows) {
        self.values.extend(other.values);
        self.targets.extend(other.targets);
    }
}
