use rustc_hash::FxHashMap;

use super::TypeChecker;
use crate::core::BindingId;
use crate::types::TypedDefinition;
use crate::types::component::DefinitionContext;
use crate::types::impl_absorption::ImplAbsorption;
use crate::types::impl_position::ImplPosition;

impl DefinitionContext for TypeChecker {
    fn reported_count(&self) -> usize {
        self.reports.diagnostics.len()
    }

    fn absorb_impls(
        &mut self,
        impls: &[ImplPosition],
        definitions: &FxHashMap<BindingId, TypedDefinition>,
        absorption: &mut ImplAbsorption,
    ) {
        TypeChecker::absorb_impls(self, impls, definitions, absorption);
    }
}
