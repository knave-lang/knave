use rustc_hash::FxHashSet;

use super::value_regions::ValueRegions;
use crate::core::BindingId;

#[derive(Default)]
pub struct LastingValues {
    pub unseen_holders: FxHashSet<BindingId>,
    pub lost_lenders: FxHashSet<BindingId>,
    pub regions_without_replacements: Option<Box<ValueRegions>>,
}
