use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::diagnostic::Diagnostics;

#[derive(Default)]
pub(in crate::types) struct Reports {
    pub(in crate::types) diagnostics: Diagnostics,
    pub(in crate::types) warnings: Diagnostics,
    pub(in crate::types) reported_unknown_try_groups: FxHashSet<BindingId>,
}
