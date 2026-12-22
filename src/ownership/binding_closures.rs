use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::closure_value::ClosureValue;
use super::held_types::HeldTypes;
use super::kind_map::KindMap;
use crate::core::BindingId;
use crate::types::Type;

#[derive(Default)]
pub(super) struct BindingClosures {
    closures: FxHashMap<BindingId, Rc<ClosureValue>>,
    kinds: KindMap,
    held: HeldTypes,
}

impl BindingClosures {
    pub(super) fn record(&mut self, binding: BindingId, closure: Rc<ClosureValue>) {
        self.kinds.insert(binding, closure.kind);
        self.closures.insert(binding, closure);
    }

    pub(super) fn record_held(&mut self, binding: BindingId, held: Type) {
        self.held.record(binding, held);
    }

    pub(super) fn held(&self) -> &HeldTypes {
        &self.held
    }

    pub(super) fn held_by(&self, binding: BindingId) -> Option<&Type> {
        self.held.get(binding)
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
