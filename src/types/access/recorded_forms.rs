use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::macros::MacroFacts;

#[derive(Default)]
pub struct RecordedForms {
    pub macros: MacroFacts,
    coerced_locals: FxHashSet<BindingId>,
}

impl RecordedForms {
    pub(in crate::types) fn record_coerced_local(&mut self, local: Option<BindingId>) {
        self.coerced_locals.extend(local);
    }

    pub fn coerced_locals(&self) -> &FxHashSet<BindingId> {
        &self.coerced_locals
    }
}
