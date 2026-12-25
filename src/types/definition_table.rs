use rustc_hash::FxHashMap;

use super::called_function::CalledFunction;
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

    pub fn with_replaced(mut self, replacements: &'p [TypedDefinition]) -> Self {
        for definition in replacements {
            if let Some(entry) = self.entries.get_mut(&definition.binding) {
                entry.definition = definition;
            }
        }
        self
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
        self.definition(CalledFunction::global(callee)?)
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
}

impl TypedDefinition {
    pub fn with_lambda(&self) -> Option<(&Self, &TypedLambda)> {
        Some((self, self.value.lambda_value()?))
    }
}
