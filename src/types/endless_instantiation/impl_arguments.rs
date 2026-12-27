use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::TypedProgram;

#[derive(Default)]
pub(in crate::types) struct ImplArguments {
    by_parameter: FxHashMap<GenericId, Vec<Type>>,
    generic_definitions: FxHashMap<GenericId, BindingId>,
}

impl ImplArguments {
    pub(super) fn in_program(program: &TypedProgram) -> Self {
        let reached = ProgramDefinitions::new(program).reached();
        let generic_definitions = reached.flat_map(|definition| {
            let params = definition.scheme.params.iter();
            params.map(|param| (param.id, definition.binding))
        });
        Self {
            by_parameter: FxHashMap::default(),
            generic_definitions: generic_definitions.collect(),
        }
    }

    pub(super) fn give(&mut self, parameter: GenericId, argument: &Type) {
        let given = self.by_parameter.entry(parameter).or_default();
        if !given.contains(argument) {
            given.push(argument.clone());
        }
    }

    pub(in crate::types) fn given_to(&self, parameter: GenericId) -> &[Type] {
        (self.by_parameter.get(&parameter)).map_or(&[], Vec::as_slice)
    }

    pub(in crate::types) fn definition_over(&self, generic: GenericId) -> Option<BindingId> {
        self.generic_definitions.get(&generic).copied()
    }
}
