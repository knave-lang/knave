use rustc_hash::{FxHashMap, FxHashSet};

use super::pointer_signature::PointerSignature;
use crate::core::BindingId;

#[derive(Default)]
pub struct FunctionPointers {
    signatures: FxHashMap<BindingId, PointerSignature>,
}

impl FunctionPointers {
    pub(super) fn new(signatures: FxHashMap<BindingId, PointerSignature>) -> Self {
        Self { signatures }
    }

    pub(super) fn without(mut self, refused: &FxHashSet<BindingId>) -> Self {
        self.signatures
            .retain(|function, _| !refused.contains(function));
        self
    }

    pub(super) fn is_empty(&self) -> bool {
        self.signatures.is_empty()
    }

    pub(super) fn contains(&self, function: BindingId) -> bool {
        self.signatures.contains_key(&function)
    }

    pub(super) fn returned_by(&self, function: BindingId) -> bool {
        (self.signatures.get(&function)).is_some_and(|signature| signature.returns_function)
    }

    pub(super) fn taken_by(&self, function: BindingId, param: BindingId) -> bool {
        (self.signatures.get(&function))
            .is_some_and(|signature| signature.parameters.contains(&param))
    }
}
