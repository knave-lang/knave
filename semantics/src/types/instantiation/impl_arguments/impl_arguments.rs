use rustc_hash::FxHashMap;

use crate::types::instantiation::StructPassage;
use crate::types::ty::{GenericId, Type};

#[derive(Default)]
pub(in crate::types) struct ImplArguments {
    by_parameter: FxHashMap<GenericId, Vec<Type>>,
    passed: FxHashMap<GenericId, Vec<(Type, StructPassage)>>,
}

impl ImplArguments {
    pub(in crate::types::instantiation) fn give(&mut self, parameter: GenericId, argument: &Type) {
        let given = self.by_parameter.entry(parameter).or_default();
        if !given.contains(argument) {
            given.push(argument.clone());
        }
    }

    pub(in crate::types::instantiation) fn pass(
        &mut self,
        parameter: GenericId,
        argument: &Type,
        passed_by: StructPassage,
    ) {
        let passed = self.passed.entry(parameter).or_default();
        passed.push((argument.clone(), passed_by));
    }

    pub(in crate::types) fn given_to(&self, parameter: GenericId) -> &[Type] {
        (self.by_parameter.get(&parameter)).map_or(&[], Vec::as_slice)
    }

    pub(in crate::types) fn passed_to(&self, parameter: GenericId) -> &[(Type, StructPassage)] {
        (self.passed.get(&parameter)).map_or(&[], Vec::as_slice)
    }
}
