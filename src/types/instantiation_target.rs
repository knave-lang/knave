use rustc_hash::FxHashMap;

use super::ty::{GenericId, Type};
use super::typed::{TypedDefinition, TypedExprKind, TypedProgram};
use crate::core::{BindingId, PrimitiveType};

pub(super) struct InstantiationTarget {
    pub(super) params: Vec<GenericId>,
    pub(super) literal: Vec<(GenericId, PrimitiveType)>,
    pub(super) body: Type,
}

impl InstantiationTarget {
    pub(super) fn all_of(typed: &TypedProgram) -> FxHashMap<BindingId, Self> {
        let definitions = (typed.modules.iter()).flat_map(|module| &module.definitions);
        let generic_functions = definitions.filter(|definition| {
            matches!(definition.value.kind, TypedExprKind::Fn(_))
                && !definition.scheme.params.is_empty()
        });
        generic_functions
            .map(|definition| (definition.binding, Self::of(definition, typed)))
            .collect()
    }

    fn of(definition: &TypedDefinition, typed: &TypedProgram) -> Self {
        let params = &definition.scheme.params;
        let literal = params.iter().filter_map(|param| {
            let literal = typed.literal_generics.get(&param.id)?;
            Some((param.id, literal.default_type()))
        });
        Self {
            params: params.iter().map(|param| param.id).collect(),
            literal: literal.collect(),
            body: definition.scheme.body.clone(),
        }
    }
}
