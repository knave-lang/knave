use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::ownership::loans::lent_place::LentPlace;

#[derive(Default)]
pub struct RootsLentAsMut {
    roots: FxHashSet<BindingId>,
}

impl RootsLentAsMut {
    pub fn note_exclusive(&mut self, lent: LentPlace<'_>) {
        if lent.is_exclusive() {
            self.roots.insert(lent.root());
        }
    }

    pub fn include(&self, root: BindingId) -> bool {
        self.roots.contains(&root)
    }
}
