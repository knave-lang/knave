use rustc_hash::FxHashMap;

use crate::types::ty::{GenericId, Type};

#[derive(Default)]
pub(in crate::types) struct ImplArguments {
    by_parameter: FxHashMap<GenericId, Vec<Type>>,
}

impl ImplArguments {
    pub(super) fn give(&mut self, parameter: GenericId, argument: &Type) {
        let given = self.by_parameter.entry(parameter).or_default();
        if !given.contains(argument) {
            given.push(argument.clone());
        }
    }

    pub(in crate::types) fn given_to(&self, parameter: GenericId) -> &[Type] {
        (self.by_parameter.get(&parameter)).map_or(&[], Vec::as_slice)
    }
}
