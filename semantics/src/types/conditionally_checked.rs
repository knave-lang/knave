use rustc_hash::FxHashSet;

use crate::core::BindingId;

pub struct ConditionallyChecked<'d> {
    pub macro_helpers: FxHashSet<BindingId>,
    pub deferred: &'d FxHashSet<BindingId>,
}
