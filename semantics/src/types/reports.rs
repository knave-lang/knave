use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::diagnostic::Diagnostics;

#[derive(Default)]
pub(super) struct Reports {
    pub(super) diagnostics: Diagnostics,
    pub(super) warnings: Diagnostics,
    pub(super) reported_unknown_try_groups: FxHashSet<BindingId>,
}
