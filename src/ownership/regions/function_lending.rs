use rustc_hash::FxHashSet;

use super::argument_lenders::Lenders;
use super::definition_uses::DefinitionUses;
use super::elision_search::ElisionSearch;
use super::function_uses::FunctionUses;
use super::region_rules::RegionRules;
use crate::core::BindingId;
use crate::types::{DefinitionTable, TypedLambda};

pub(super) struct FunctionLending<'a> {
    uses: DefinitionUses<'a>,
}

impl<'a> FunctionLending<'a> {
    pub(super) fn new(rules: &'a dyn RegionRules, definitions: &'a DefinitionTable<'a>) -> Self {
        Self {
            uses: DefinitionUses::new(rules, definitions),
        }
    }

    pub(super) fn sharing(
        &self,
        definition: BindingId,
        lambda: &TypedLambda,
    ) -> FxHashSet<BindingId> {
        (self.uses.of(definition, lambda).iter())
            .filter_map(|function| self.shared_with(function))
            .flatten()
            .collect()
    }

    fn shared_with(&self, function: &FunctionUses) -> Option<Lenders> {
        let mut shared = function.lenders.clone()?;
        shared.insert(function.function);
        (!ElisionSearch::new(&self.uses).reaches_from(&function.passes)).then_some(shared)
    }
}
