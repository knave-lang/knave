use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::closure_value::ClosureValue;
use super::kind_map::KindMap;
use crate::core::BindingId;

#[derive(Default)]
pub(super) struct BindingClosures {
    closures: FxHashMap<BindingId, Rc<ClosureValue>>,
    kinds: KindMap,
}

impl BindingClosures {
    pub(super) fn record(&mut self, binding: BindingId, closure: Rc<ClosureValue>) {
        self.kinds.insert(binding, closure.kind);
        self.closures.insert(binding, closure);
    }

    pub(super) fn kinds(&self) -> &KindMap {
        &self.kinds
    }

    pub(super) fn capture_of(&self, binding: BindingId) -> Option<BindingId> {
        self.closures.get(&binding)?.capture
    }

    pub(super) fn returned_by(&self, binding: BindingId) -> Option<Rc<ClosureValue>> {
        self.closures.get(&binding)?.returned.clone()
    }
}
