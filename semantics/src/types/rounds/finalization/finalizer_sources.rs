use crate::core::BindingArena;
use crate::types::bounds::AdmissibleTypes;
use crate::types::declarations::{Declarations, GenericRegistry};
use crate::types::passing::ViewArgumentBorrows;
use crate::types::templates::{IndexChecks, TemplateBorrows};
use crate::types::traits::ImplSelector;
use crate::types::ty::{Bound, TypeDisplay};
use crate::types::typed::BodyHeldTypes;
use crate::types::unification::Unifier;

#[derive(Clone, Copy)]
pub(in crate::types) struct FinalizerSources<'c> {
    declarations: &'c Declarations,
    bindings: &'c BindingArena,
    body_held_types: &'c BodyHeldTypes,
}

impl<'c> FinalizerSources<'c> {
    pub(in crate::types) fn new(
        declarations: &'c Declarations,
        bindings: &'c BindingArena,
        body_held_types: &'c BodyHeldTypes,
    ) -> Self {
        Self {
            declarations,
            bindings,
            body_held_types,
        }
    }

    pub(in crate::types) fn impl_selector(&self) -> ImplSelector<'c> {
        ImplSelector::new(self.declarations)
    }

    pub(in crate::types) fn display<'a>(&self, generics: &'a GenericRegistry) -> TypeDisplay<'a>
    where
        'c: 'a,
    {
        TypeDisplay::of_declarations(self.bindings, generics.params(), self.declarations)
    }

    pub(in crate::types) fn admissible_types<'a>(
        &self,
        generics: &'a GenericRegistry,
    ) -> AdmissibleTypes<'a>
    where
        'c: 'a,
    {
        AdmissibleTypes::new(generics.params(), &self.declarations.traits().table)
    }

    pub(in crate::types) fn index_checks<'a>(
        &self,
        templates: &'a TemplateBorrows,
    ) -> IndexChecks<'a>
    where
        'c: 'a,
    {
        IndexChecks::new(templates, self.declarations.types())
    }

    pub(in crate::types) fn view_argument_borrows<'a>(
        &self,
        unifier: &'a Unifier,
    ) -> ViewArgumentBorrows<'a>
    where
        'c: 'a,
    {
        ViewArgumentBorrows::new(self.declarations.types(), self.body_held_types, unifier)
    }

    pub(in crate::types) fn generic_bounds(&self, bounds: Vec<Bound>) -> Vec<Bound> {
        self.declarations
            .traits()
            .table
            .inclusions()
            .generic_bounds(bounds)
    }
}
