use rustc_hash::FxHashSet;

use crate::core::BindingId;

#[derive(Default, PartialEq, Eq)]
pub struct StoredLenders {
    positions: FxHashSet<(BindingId, usize)>,
}

impl StoredLenders {
    pub fn include(&self, function: BindingId, position: usize) -> bool {
        self.positions.contains(&(function, position))
    }
}

impl FromIterator<(BindingId, usize)> for StoredLenders {
    fn from_iter<I: IntoIterator<Item = (BindingId, usize)>>(positions: I) -> Self {
        Self {
            positions: positions.into_iter().collect(),
        }
    }
}
