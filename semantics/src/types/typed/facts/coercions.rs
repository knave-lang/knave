use rustc_hash::FxHashSet;

use crate::core::BindingId;

#[derive(Default)]
pub struct Coercions {
    locals: FxHashSet<BindingId>,
}

impl Coercions {
    pub(in crate::types) fn record_local(&mut self, local: Option<BindingId>) {
        self.locals.extend(local);
    }

    pub fn locals(&self) -> &FxHashSet<BindingId> {
        &self.locals
    }
}
