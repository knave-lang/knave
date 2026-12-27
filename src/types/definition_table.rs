use rustc_hash::FxHashMap;

use super::called_function::CalledFunction;
use super::declarations::TraitDeclarations;
use super::definition_entry::DefinitionEntry;
use super::typed::{
    TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedProgram,
};
use crate::core::{BindingId, RustTemplate};

pub struct DefinitionTable<'p> {
    entries: FxHashMap<BindingId, DefinitionEntry<'p>>,
}

impl<'p> DefinitionTable<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self {
            entries: program
                .modules
                .iter()
                .flat_map(|module| {
                    module.definitions.iter().map(move |definition| {
                        let entry = DefinitionEntry {
                            definition,
                            module: module.id,
                        };
                        (definition.binding, entry)
                    })
                })
                .collect(),
        }
    }

    pub fn entry(&self, binding: BindingId) -> Option<DefinitionEntry<'p>> {
        self.entries.get(&binding).copied()
    }

    pub fn definition(&self, binding: BindingId) -> Option<&'p TypedDefinition> {
        self.entry(binding).map(|entry| entry.definition)
    }

    pub fn called_function<'e>(&self, call: &'e TypedExpr) -> Option<CalledFunction<'p, 'e>> {
        let TypedExprKind::Call(callee, arguments) = &call.kind else {
            return None;
        };
        let (definition, lambda) =
            (self.called_definition(callee)).and_then(TypedDefinition::with_lambda)?;
        Some(CalledFunction {
            function: definition.binding,
            lambda,
            arguments,
        })
    }

    pub fn called_definition(&self, callee: &TypedExpr) -> Option<&'p TypedDefinition> {
        self.definition(Self::called_global(callee)?)
    }

    pub fn called_template<'e>(&self, callee: &'e TypedExpr) -> Option<&'e RustTemplate>
    where
        'p: 'e,
    {
        let value = (self.called_definition(callee)).map_or(callee, |definition| &definition.value);
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => Some(template),
            _ => None,
        }
    }

    pub fn called_global(callee: &TypedExpr) -> Option<BindingId> {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) => Some(function),
            _ => None,
        }
    }
}

impl TypedDefinition {
    pub fn with_lambda(&self) -> Option<(&Self, &TypedLambda)> {
        Some((self, self.value.lambda_value()?))
    }

    pub fn is_trait_method(&self, traits: &TraitDeclarations) -> bool {
        traits.methods().get(&self.binding).is_some()
    }

    pub fn is_written_in_knave(&self, traits: &TraitDeclarations) -> bool {
        self.value.lambda_value().is_some() || self.is_trait_method(traits)
    }
}
