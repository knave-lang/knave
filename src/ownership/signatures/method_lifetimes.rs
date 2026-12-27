use rustc_hash::FxHashSet;

#[derive(Default)]
pub struct MethodLifetimes {
    elided: FxHashSet<usize>,
    shared: FxHashSet<usize>,
}

impl MethodLifetimes {
    pub(super) fn sharing(called_with_local: FxHashSet<usize>, flowing: FxHashSet<usize>) -> Self {
        Self {
            elided: called_with_local,
            shared: flowing,
        }
    }

    pub(super) fn eliding(called_with_local: FxHashSet<usize>, flowing: FxHashSet<usize>) -> Self {
        Self {
            elided: called_with_local.union(&flowing).copied().collect(),
            shared: FxHashSet::default(),
        }
    }

    pub fn elided(&self) -> &FxHashSet<usize> {
        &self.elided
    }

    pub fn sharing_positions(&self) -> &FxHashSet<usize> {
        &self.shared
    }

    pub fn shares_lifetime(&self) -> bool {
        !self.shared.is_empty()
    }

    pub fn takes_shared_lifetime(&self, position: usize) -> bool {
        self.shared.contains(&position)
    }

    pub fn keeps_own_lifetime(&self, position: usize) -> bool {
        self.shares_lifetime() && !self.takes_shared_lifetime(position)
    }
}
