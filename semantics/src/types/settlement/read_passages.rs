use rustc_hash::FxHashMap;

use super::passed_struct::PassedStruct;
use crate::types::ty::GenericId;

pub(super) struct ReadPassages {
    by_parameter: FxHashMap<GenericId, Vec<PassedStruct>>,
}

impl ReadPassages {
    pub(super) fn new(by_parameter: FxHashMap<GenericId, Vec<PassedStruct>>) -> Self {
        Self { by_parameter }
    }

    pub(super) fn to(&self, parameter: GenericId) -> &[PassedStruct] {
        (self.by_parameter.get(&parameter)).map_or(&[], Vec::as_slice)
    }
}
