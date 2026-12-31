use rustc_hash::FxHashMap;

use super::stored_lenders::StoredLenders;
use crate::core::BindingId;
use crate::types::owners::NameHome;

#[derive(Default)]
pub struct LastingLenders {
    pub parameters: StoredLenders,
    pub arm_binders: FxHashMap<BindingId, NameHome>,
}
