use rustc_hash::FxHashSet;

use crate::core::BindingId;

pub struct ConditionallyChecked<'d> {
    pub macro_helpers: FxHashSet<BindingId>,
    pub reached_deferred: &'d FxHashSet<BindingId>,
}
