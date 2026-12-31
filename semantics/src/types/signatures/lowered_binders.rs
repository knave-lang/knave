use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::ty::{GenericId, GenericParam};

#[derive(Default)]
pub(in crate::types) struct LoweredBinders {
    pub(in crate::types) lifetimes: Vec<BindingId>,
    pub(in crate::types) params: Vec<GenericParam>,
    pub(in crate::types) scope: FxHashMap<BindingId, GenericId>,
}
