use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::instantiation::{LiteralGenerics, UseTypes};
use crate::types::signatures::WrittenSignatures;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::{TypedDefinition, TypedExprKind, TypedProgram};

pub(in crate::types) struct InstantiationTarget {
    params: Vec<GenericId>,
    literals: LiteralGenerics,
    body: Type,
    written: bool,
}

impl InstantiationTarget {
    pub(in crate::types) fn all_of(
        typed: &TypedProgram,
        written: &WrittenSignatures,
    ) -> FxHashMap<BindingId, Self> {
        let definitions = (typed.modules.iter()).flat_map(|module| &module.definitions);
        let generic_functions = definitions.filter(|definition| {
            matches!(definition.value.kind, TypedExprKind::Fn(_))
                && !definition.scheme.params.is_empty()
        });
        generic_functions
            .map(|definition| {
                let target = Self::of(definition, typed, written);
                (definition.binding, target)
            })
            .collect()
    }

    fn of(definition: &TypedDefinition, typed: &TypedProgram, written: &WrittenSignatures) -> Self {
        let params = &definition.scheme.params;
        let literals = params.iter().filter_map(|param| {
            let literal = typed.generic_origins.literal(param.id)?;
            Some((param.id, literal.default_primitive()?))
        });
        Self {
            params: params.iter().map(|param| param.id).collect(),
            literals: LiteralGenerics::new(literals.collect()),
            body: definition.scheme.body.clone(),
            written: written.contains(definition.binding),
        }
    }

    pub(in crate::types) fn params(&self) -> &[GenericId] {
        &self.params
    }

    pub(in crate::types) fn literals(&self) -> &LiteralGenerics {
        &self.literals
    }

    pub(in crate::types) fn is_written(&self) -> bool {
        self.written
    }

    pub(in crate::types) fn instantiated(&self, substitution: &FxHashMap<GenericId, Type>) -> Type {
        self.body.substitute(substitution)
    }

    pub(in crate::types) fn types_given(&self, actual: &Type) -> UseTypes {
        UseTypes::of(&self.params, &self.body, actual)
    }
}
