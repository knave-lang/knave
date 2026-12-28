use std::collections::BTreeMap;

use super::function_uses::FunctionUses;
use super::sited_use::SitedUse;
use crate::core::BindingId;
use crate::types::ty::GenericId;

#[derive(Default)]
pub struct DefinitionUses {
    by_definition: BTreeMap<BindingId, FunctionUses>,
}

impl DefinitionUses {
    pub(in crate::types) fn new(by_definition: BTreeMap<BindingId, FunctionUses>) -> Self {
        Self { by_definition }
    }

    pub(in crate::types) fn iter(&self) -> impl Iterator<Item = (BindingId, &FunctionUses)> {
        (self.by_definition.iter()).map(|(binding, uses)| (*binding, uses))
    }

    pub(in crate::types) fn of(&self, binding: BindingId) -> Option<&FunctionUses> {
        self.by_definition.get(&binding)
    }

    pub(in crate::types) fn has_none_of(&self, binding: BindingId) -> bool {
        self.of(binding).is_none_or(FunctionUses::is_unused)
    }

    pub fn sited(&self, binding: BindingId, generic: GenericId) -> Vec<SitedUse> {
        (self.of(binding)).map_or_else(Vec::new, |uses| uses.sited_uses(generic))
    }

    pub fn passed(&self, binding: BindingId, generic: GenericId) -> Vec<SitedUse> {
        (self.of(binding)).map_or_else(Vec::new, |uses| uses.passed_types(generic))
    }
}
