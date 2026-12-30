use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::ownership::loans::value_regions::ValueRegions;

#[derive(Default)]
pub struct LastingValues {
    pub unseen_holders: FxHashSet<BindingId>,
    pub lost_lenders: FxHashSet<BindingId>,
    pub regions_without_replacements: Option<Box<ValueRegions>>,
}
