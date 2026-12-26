use rustc_hash::{FxHashMap, FxHashSet};

use super::open_scheme::OpenScheme;
use crate::core::BindingId;

#[derive(Default)]
pub struct UnreachedFunctions {
    functions: FxHashSet<BindingId>,
    callees: FxHashMap<BindingId, OpenScheme>,
}

impl UnreachedFunctions {
    pub(super) fn new(
        functions: FxHashSet<BindingId>,
        callees: FxHashMap<BindingId, OpenScheme>,
    ) -> Self {
        Self { functions, callees }
    }

    pub(in crate::types) fn include(&self, function: BindingId) -> bool {
        self.functions.contains(&function)
    }

    pub(in crate::types) fn scheme_seen_by(
        &self,
        caller: BindingId,
        callee: BindingId,
    ) -> Option<&OpenScheme> {
        let is_unreached = self.include(caller);
        self.callees.get(&callee).filter(|_| is_unreached)
    }
}
