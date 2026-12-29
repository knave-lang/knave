use rustc_hash::FxHashSet;

use super::stored_lenders::StoredLenders;
use crate::core::BindingId;

#[derive(Default)]
pub struct LastingLenders {
    pub parameters: StoredLenders,
    pub arm_binders: FxHashSet<BindingId>,
}
