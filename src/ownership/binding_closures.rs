use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::closure_value::ClosureValue;
use super::kind_map::KindMap;
use crate::core::BindingId;
use crate::types::ClosureKind;

#[derive(Default)]
pub(super) struct BindingClosures {
    closures: FxHashMap<BindingId, Rc<ClosureValue>>,
}

impl BindingClosures {
    pub(super) fn record(&mut self, binding: BindingId, closure: Rc<ClosureValue>) {
        self.closures.insert(binding, closure);
    }

    pub(super) fn kinds(&self) -> KindMap {
        let kinds: FxHashMap<BindingId, ClosureKind> = self
            .closures
            .iter()
            .map(|(binding, closure)| (*binding, closure.kind))
            .collect();
        KindMap::from(kinds)
    }

    pub(super) fn kind_of(&self, binding: BindingId) -> Option<ClosureKind> {
        Some(self.closures.get(&binding)?.kind)
    }

    pub(super) fn capture_of(&self, binding: BindingId) -> Option<BindingId> {
        self.closures.get(&binding)?.capture
    }

    pub(super) fn returned_by(&self, binding: BindingId) -> Option<Rc<ClosureValue>> {
        self.closures.get(&binding)?.returned.clone()
    }
}
