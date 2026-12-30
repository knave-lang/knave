use rustc_hash::{FxBuildHasher, FxHashSet};

use crate::core::BindingId;

#[derive(Clone)]
pub struct CompileTimeRoots {
    ran: FxHashSet<BindingId>,
    named: FxHashSet<BindingId>,
}

impl CompileTimeRoots {
    pub fn new(ran: FxHashSet<BindingId>, named: FxHashSet<BindingId>) -> Self {
        Self { ran, named }
    }

    pub fn ran_where(&self, selects: impl Fn(BindingId) -> bool) -> FxHashSet<BindingId> {
        let mut selected = FxHashSet::with_capacity_and_hasher(self.ran.len(), FxBuildHasher);
        selected.extend(self.ran.iter().copied().filter(|binding| selects(*binding)));
        selected
    }

    pub fn contains(&self, binding: BindingId) -> bool {
        self.ran.contains(&binding) || self.named.contains(&binding)
    }
}
