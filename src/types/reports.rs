mod error_recovery;
mod pattern_binders;
mod pattern_types;
mod recovered_pattern;
mod recursive_try_warning;

use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::diagnostic::Diagnostics;
pub(super) use error_recovery::{ErrorRecovery, PatternBinder};
pub(super) use pattern_binders::PatternBinders;
pub use pattern_types::PatternTypes;
pub(super) use recovered_pattern::RecoveredPattern;
pub(super) use recursive_try_warning::RecursiveTryWarning;

#[derive(Default)]
pub(super) struct Reports {
    pub(super) diagnostics: Diagnostics,
    pub(super) warnings: Diagnostics,
    pub(super) recovery: ErrorRecovery,
    pub(super) reported_unknown_try_groups: FxHashSet<BindingId>,
}

impl Reports {
    pub(super) fn stopping_count(&self) -> usize {
        if self.recovery.passes_over_errors() {
            0
        } else {
            self.diagnostics.len()
        }
    }
}
