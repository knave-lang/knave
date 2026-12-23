use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::typed::TypedExpr;

#[derive(Default)]
pub(super) struct CompiledCode {
    uses: FxHashSet<*const TypedExpr>,
    run_locals: FxHashSet<BindingId>,
}

impl CompiledCode {
    pub(super) fn record_use(&mut self, used: &TypedExpr) {
        self.uses.insert(used);
    }

    pub(super) fn record_run(&mut self, local: BindingId) {
        self.run_locals.insert(local);
    }

    pub(super) fn surely_uses(&self, used: &TypedExpr) -> bool {
        self.uses.contains(&std::ptr::from_ref(used))
    }

    pub(super) fn surely_runs(&self, local: BindingId) -> bool {
        self.run_locals.contains(&local)
    }
}
