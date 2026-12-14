use rustc_hash::FxHashSet;

use crate::core::BindingId;

pub struct ConditionallyChecked {
    pub macro_helpers: FxHashSet<BindingId>,
    pub deferred: FxHashSet<BindingId>,
}
