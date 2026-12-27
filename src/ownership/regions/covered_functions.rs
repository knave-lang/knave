use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{DefinitionTable, TypedDefinition, TypedLambda};

pub(super) struct CoveredFunctions<'a> {
    definitions: &'a DefinitionTable<'a>,
    covered: &'a FxHashSet<BindingId>,
}

impl<'a> CoveredFunctions<'a> {
    pub(super) fn new(
        definitions: &'a DefinitionTable<'a>,
        covered: &'a FxHashSet<BindingId>,
    ) -> Self {
        Self {
            definitions,
            covered,
        }
    }

    pub(super) fn definitions(&self) -> impl Iterator<Item = &'a TypedDefinition> {
        (self.covered.iter()).filter_map(|binding| self.definitions.definition(*binding))
    }

    pub(super) fn lambda(&self, function: BindingId) -> Option<&'a TypedLambda> {
        self.definition(function)?.value.lambda_value()
    }

    pub(super) fn definition(&self, function: BindingId) -> Option<&'a TypedDefinition> {
        (self.definitions.definition(function))
            .filter(|definition| self.covered.contains(&definition.binding))
    }
}
