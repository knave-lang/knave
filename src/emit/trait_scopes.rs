use std::collections::BTreeSet;

use rustc_hash::FxHashMap;

use super::declared_traits::DeclaredTraits;
use super::trait_scope::TraitScope;
use super::trait_use_search::TraitUseSearch;
use crate::core::{BindingId, ModuleId};
use crate::types::{TypedExpr, TypedProgram};

pub struct TraitScopes<'p> {
    program: &'p TypedProgram,
    used: FxHashMap<ModuleId, BTreeSet<BindingId>>,
    declared: DeclaredTraits<'p>,
}

impl<'p> TraitScopes<'p> {
    const NONE_USED: &'static BTreeSet<BindingId> = &BTreeSet::new();

    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            used: FxHashMap::default(),
            declared: DeclaredTraits::new(program),
        }
    }

    pub(super) fn record_uses(&mut self, module: ModuleId, body: &TypedExpr) {
        let used = self.used.entry(module).or_default();
        TraitUseSearch::new(self.program).collect(body, used);
    }

    pub(super) fn of_module(&self, module: ModuleId) -> TraitScope<'_> {
        let used = self.used.get(&module).unwrap_or(Self::NONE_USED);
        TraitScope::new(module, used, &self.declared)
    }
}
