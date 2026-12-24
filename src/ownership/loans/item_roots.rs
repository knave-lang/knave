use rustc_hash::FxHashSet;

use crate::core::BindingId;

#[derive(Default)]
pub struct ItemRoots {
    pub lent: FxHashSet<BindingId>,
    pub held: FxHashSet<BindingId>,
}
