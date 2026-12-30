use std::collections::BTreeSet;

use rustc_hash::FxHashMap;

use super::declared_traits::DeclaredTraits;
use super::plan::TraitUseSearch;
use super::trait_scope::TraitScope;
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

    pub(super) fn declared(&self) -> &DeclaredTraits<'p> {
        &self.declared
    }

    pub(super) fn hold_the_method_in_another_trait(
        &self,
        rust_name: &str,
        trait_binding: BindingId,
    ) -> bool {
        (self.program.modules.iter())
            .map(|module| self.of_module(module.id))
            .any(|scope| {
                scope.has_the_method_in_another_trait(rust_name, trait_binding)
                    && scope.includes(trait_binding)
            })
    }

    pub(super) fn import_a_trait_beside(
        &self,
        trait_binding: BindingId,
        is_wanted: &dyn Fn(BindingId) -> bool,
    ) -> bool {
        (self.program.modules.iter())
            .map(|module| self.of_module(module.id))
            .any(|scope| scope.includes(trait_binding) && scope.imported().any(is_wanted))
    }

    pub(super) fn of_module(&self, module: ModuleId) -> TraitScope<'_> {
        let used = self.used.get(&module).unwrap_or(Self::NONE_USED);
        TraitScope::new(module, used, &self.declared)
    }
}
