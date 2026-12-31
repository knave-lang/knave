use rustc_hash::FxHashMap;

use super::function_uses::{LiteralGenerics, UseTypes};
use super::ty::{GenericId, Type};
use super::typed::{TypedDefinition, TypedExprKind, TypedProgram};
use super::written_signatures::WrittenSignatures;
use crate::core::BindingId;

pub(super) struct InstantiationTarget {
    params: Vec<GenericId>,
    literals: LiteralGenerics,
    body: Type,
    written: bool,
}

impl InstantiationTarget {
    pub(super) fn all_of(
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

    pub(super) fn params(&self) -> &[GenericId] {
        &self.params
    }

    pub(super) fn body(&self) -> &Type {
        &self.body
    }

    pub(super) fn literals(&self) -> &LiteralGenerics {
        &self.literals
    }

    pub(super) fn is_written(&self) -> bool {
        self.written
    }

    pub(super) fn instantiated(&self, substitution: &FxHashMap<GenericId, Type>) -> Type {
        self.body.substitute(substitution)
    }

    pub(super) fn types_given(&self, actual: &Type) -> UseTypes {
        UseTypes::of(&self.params, &self.body, actual)
    }
}
