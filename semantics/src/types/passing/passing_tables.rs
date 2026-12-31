use rustc_hash::FxHashMap;

use crate::core::BindingArena;
use crate::source::Span;
use crate::types::bounds::DeclaredGenericBounds;
use crate::types::collected_facts::CollectedFacts;
use crate::types::copy::CopyRules;
use crate::types::declarations::Declarations;
use crate::types::declarations::DeclaredTypes;
use crate::types::display::TypeDisplay;
use crate::types::ty::{GenericId, GenericParam};
use crate::types::unification::Unification;
use crate::types::unifier::Unifier;

#[derive(Clone, Copy)]
pub(in crate::types) struct PassingTables<'a> {
    pub(in crate::types) declarations: &'a Declarations,
    pub(in crate::types) bindings: &'a BindingArena,
    pub(in crate::types) generics: &'a FxHashMap<GenericId, GenericParam>,
    pub(in crate::types) collected: &'a CollectedFacts,
    pub(in crate::types) enclosing: Option<Span>,
}

impl<'a> PassingTables<'a> {
    pub(in crate::types) fn unification<'u>(&self, unifier: &'u mut Unifier) -> Unification<'u>
    where
        'a: 'u,
    {
        Unification::new(unifier, self.display(), self.declared_types())
            .within(self.enclosing, self.collected.literals.literal_defaults())
    }

    pub(in crate::types) fn display(&self) -> TypeDisplay<'a> {
        TypeDisplay::of_declarations(self.bindings, self.generics, self.declarations)
    }

    pub(in crate::types) fn declared_bounds(&self) -> DeclaredGenericBounds<'a> {
        DeclaredGenericBounds::new(self.generics)
    }

    pub(in crate::types) fn declared_types(&self) -> DeclaredTypes<'a> {
        DeclaredTypes::new(self.declarations.types())
    }

    pub(in crate::types) fn copy_rules(&self) -> CopyRules<'a> {
        CopyRules::new(self.declarations, self.generics)
    }
}
