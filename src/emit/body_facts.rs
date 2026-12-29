use std::collections::BTreeSet;

use rustc_hash::FxHashMap;

use super::body_search::BodySearch;
use super::declared_traits::DeclaredTraits;
use super::trait_scope::TraitScope;
use crate::core::{BindingId, ModuleId};
use crate::types::{TypedExpr, TypedProgram};

pub struct BodyFacts<'p> {
    program: &'p TypedProgram,
    used_traits: FxHashMap<ModuleId, BTreeSet<BindingId>>,
    declared_traits: DeclaredTraits<'p>,
    reference_a_borrow: bool,
}

impl<'p> BodyFacts<'p> {
    const NONE_USED: &'static BTreeSet<BindingId> = &BTreeSet::new();

    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            used_traits: FxHashMap::default(),
            declared_traits: DeclaredTraits::new(program),
            reference_a_borrow: false,
        }
    }

    pub(super) fn record(&mut self, module: ModuleId, body: &TypedExpr) {
        let used_traits = self.used_traits.entry(module).or_default();
        let search = BodySearch::new(self.program, used_traits).of(body);
        self.reference_a_borrow |= search.finds_a_referenced_borrow();
    }

    pub(super) fn trait_scope(&self, module: ModuleId) -> TraitScope<'_> {
        let used = self.used_traits.get(&module).unwrap_or(Self::NONE_USED);
        TraitScope::new(module, used, &self.declared_traits)
    }

    pub(super) fn reference_a_borrow(&self) -> bool {
        self.reference_a_borrow
    }
}
