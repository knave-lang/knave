use rustc_hash::FxHashMap;

use super::TypeShape;
use crate::core::BindingId;
use crate::types::scheme_bindings::SchemeBindings;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::TypedDefinition;

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct Instance {
    definition: BindingId,
    arguments: Vec<Type>,
}

impl Instance {
    pub(super) fn of(definition: &TypedDefinition, instantiated: &Type) -> Self {
        let bindings = SchemeBindings::new(definition).by_generic(instantiated);
        let params = definition.scheme.params.iter();
        let arguments = params.map(|param| {
            let bound = bindings.get(&param.id);
            bound.map_or(Type::Generic(param.id), Type::without_written_lifetimes)
        });
        Self {
            definition: definition.binding,
            arguments: arguments.collect(),
        }
    }

    pub(super) fn of_method(method: BindingId, impl_arguments: &[Type]) -> Self {
        let arguments = impl_arguments.iter().map(Type::without_written_lifetimes);
        Self {
            definition: method,
            arguments: arguments.collect(),
        }
    }

    pub(super) fn definition(&self) -> BindingId {
        self.definition
    }

    pub(super) fn arguments(&self) -> &[Type] {
        &self.arguments
    }

    pub(super) fn replacements(&self, definition: &TypedDefinition) -> FxHashMap<GenericId, Type> {
        let params = definition.scheme.params.iter().map(|param| param.id);
        params.zip(self.arguments.iter().cloned()).collect()
    }

    pub(super) fn size(&self) -> usize {
        let arguments = self.arguments.iter();
        arguments
            .map(|argument| TypeShape::of(argument).size())
            .sum()
    }
}
