use super::admissible_types::AdmissibleTypes;
use super::body_held_types::BodyHeldTypes;
use super::declarations::Declarations;
use super::display::TypeDisplay;
use super::generic_registry::GenericRegistry;
use super::impls::ImplSelector;
use super::index_checks::IndexChecks;
use super::passing::ViewArgumentBorrows;
use super::schemes::Schemes;
use super::templates::TemplateBorrows;
use super::ty::Bound;
use super::unifier::Unifier;
use crate::core::BindingArena;

#[derive(Clone, Copy)]
pub(super) struct FinalizerSources<'c> {
    declarations: &'c Declarations,
    bindings: &'c BindingArena,
    body_held_types: &'c BodyHeldTypes,
}

impl<'c> FinalizerSources<'c> {
    pub(super) fn new(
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

    pub(super) fn impl_selector<'a>(&self, schemes: &'a Schemes) -> ImplSelector<'a>
    where
        'c: 'a,
    {
        ImplSelector::new(self.declarations, schemes)
    }

    pub(super) fn display<'a>(&self, generics: &'a GenericRegistry) -> TypeDisplay<'a>
    where
        'c: 'a,
    {
        TypeDisplay::of_declarations(self.bindings, generics.params(), self.declarations)
    }

    pub(super) fn admissible_types<'a>(&self, generics: &'a GenericRegistry) -> AdmissibleTypes<'a>
    where
        'c: 'a,
    {
        AdmissibleTypes::new(generics.params(), &self.declarations.traits().table)
    }

    pub(super) fn index_checks<'a>(&self, templates: &'a TemplateBorrows) -> IndexChecks<'a>
    where
        'c: 'a,
    {
        IndexChecks::new(templates, self.declarations.types())
    }

    pub(super) fn view_argument_borrows<'a>(&self, unifier: &'a Unifier) -> ViewArgumentBorrows<'a>
    where
        'c: 'a,
    {
        ViewArgumentBorrows::new(self.declarations.types(), self.body_held_types, unifier)
    }

    pub(super) fn generic_bounds(&self, bounds: Vec<Bound>) -> Vec<Bound> {
        self.declarations
            .traits()
            .table
            .inclusions()
            .generic_bounds(bounds)
    }
}
