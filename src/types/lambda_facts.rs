use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;

#[derive(Default)]
pub struct LambdaFacts {
    pub stored_parameters: FxHashSet<BindingId>,
    pub mutable_bindings: FxHashSet<BindingId>,
    pub borrowing: FxHashMap<BindingId, FxHashSet<BindingId>>,
}
