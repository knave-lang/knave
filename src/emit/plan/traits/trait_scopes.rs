use std::collections::BTreeSet;

use rustc_hash::FxHashMap;

use super::declared_traits::DeclaredTraits;
use super::trait_scope::TraitScope;
use crate::core::{BindingId, ModuleId};
use crate::emit::plan::planned_definitions::PlannedDefinitions;
use crate::emit::trait_use_search::TraitUseSearch;
use crate::types::{TypedExpr, TypedProgram};

pub struct TraitScopes<'p> {
    program: &'p TypedProgram,
    used: FxHashMap<ModuleId, BTreeSet<BindingId>>,
    declared: DeclaredTraits<'p>,
}

impl<'p> TraitScopes<'p> {
    const NONE_USED: &'static BTreeSet<BindingId> = &BTreeSet::new();

    pub fn of_bodies(
        program: &'p TypedProgram,
        definitions: &PlannedDefinitions,
        bodies: Vec<(ModuleId, BindingId)>,
    ) -> Self {
        let mut scopes = Self {
            program,
            used: FxHashMap::default(),
            declared: DeclaredTraits::new(program),
        };
        for (module, body) in bodies {
            if let Some(definition) = definitions.get(body) {
                scopes.record_uses(module, &definition.value);
            }
        }
        scopes
    }

    fn record_uses(&mut self, module: ModuleId, body: &TypedExpr) {
        let used = self.used.entry(module).or_default();
        TraitUseSearch::new(self.program).collect(body, used);
    }

    pub fn of_module(&self, module: ModuleId) -> TraitScope<'_> {
        let used = self.used.get(&module).unwrap_or(Self::NONE_USED);
        TraitScope::new(module, used, &self.declared)
    }
}
