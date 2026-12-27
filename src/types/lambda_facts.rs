use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;

#[derive(Default)]
pub struct LambdaFacts {
    pub borrowing: FxHashMap<BindingId, FxHashSet<BindingId>>,
    pub mutable: FxHashSet<BindingId>,
}
