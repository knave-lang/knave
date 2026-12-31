use std::cell::OnceCell;
use std::collections::BTreeMap;

use rustc_hash::FxHashMap;

use super::function_uses::FunctionUses;
use super::sited_use::SitedUse;
use crate::core::BindingId;
use crate::types::ty::{GenericId, Type};

#[derive(Default)]
pub struct DefinitionUses {
    by_definition: BTreeMap<BindingId, FunctionUses>,
    functions_by_parameter: OnceCell<FxHashMap<GenericId, Vec<BindingId>>>,
}

impl DefinitionUses {
    pub(in crate::types) fn new(by_definition: BTreeMap<BindingId, FunctionUses>) -> Self {
        Self {
            by_definition,
            functions_by_parameter: OnceCell::new(),
        }
    }

    pub(in crate::types) fn iter(&self) -> impl Iterator<Item = (BindingId, &FunctionUses)> {
        (self.by_definition.iter()).map(|(binding, uses)| (*binding, uses))
    }

    pub(in crate::types) fn of(&self, binding: BindingId) -> Option<&FunctionUses> {
        self.by_definition.get(&binding)
    }

    pub(in crate::types) fn types_passed_to(
        &self,
        literal: GenericId,
    ) -> impl Iterator<Item = &Type> {
        (self.functions_over(literal).iter())
            .filter_map(|function| self.of(*function))
            .flat_map(move |function| function.uses_of(literal))
            .filter_map(move |(_, used)| used.traced(literal))
            .flatten()
    }

    pub(in crate::types) fn functions_over(&self, parameter: GenericId) -> &[BindingId] {
        let functions = self
            .functions_by_parameter
            .get_or_init(|| self.by_parameter());
        functions.get(&parameter).map_or(&[], Vec::as_slice)
    }

    fn by_parameter(&self) -> FxHashMap<GenericId, Vec<BindingId>> {
        let mut functions: FxHashMap<GenericId, Vec<BindingId>> = FxHashMap::default();
        for (binding, uses) in self.iter() {
            for parameter in uses.target().params() {
                functions.entry(*parameter).or_default().push(binding);
            }
        }
        functions
    }

    pub fn sited(&self, binding: BindingId, generic: GenericId) -> Vec<SitedUse> {
        (self.of(binding)).map_or_else(Vec::new, |uses| uses.sited_uses(generic))
    }

    pub fn passed(&self, binding: BindingId, generic: GenericId) -> Vec<SitedUse> {
        (self.of(binding)).map_or_else(Vec::new, |uses| uses.passed_types(generic))
    }
}
