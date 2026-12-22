use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::diagnostic::Diagnostic;

pub struct KindReport {
    pub mutable_bindings: FxHashSet<BindingId>,
    pub refusals: FxHashMap<BindingId, Vec<Diagnostic>>,
}
