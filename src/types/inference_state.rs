use super::assumed_collections::AssumedCollections;
use super::copy::InferredCopies;
use super::generalization::Generalization;
use super::generic_declarations::GenericDeclarations;
use super::generic_registry::GenericRegistry;
use super::implied_bounds::ImpliedBounds;
use super::instantiation::Instantiation;
use super::peeling::ReferencePeeling;
use super::pinnable_variables::PinnableVariables;
use super::pinning::LiteralDefaults;
use super::ty::TypeVar;
use super::unifier::{LiteralKind, Unifier};
use crate::source::Span;

#[derive(Default)]
pub(super) struct InferenceState {
    pub(super) unifier: Unifier,
    pub(super) generics: GenericRegistry,
    pub(super) implied_bounds: ImpliedBounds,
    pub(super) literal_defaults: LiteralDefaults,
    pub(super) inferred_copies: InferredCopies,
    pub(super) assumed_collections: AssumedCollections,
    pub(super) default_literal_parameters: bool,
}

impl InferenceState {
    pub(super) fn reference_peeling(&self) -> ReferencePeeling<'_> {
        ReferencePeeling::new(&self.unifier)
    }

    pub(super) fn instantiation(&mut self) -> Instantiation<'_> {
        Instantiation::new(&self.generics, &self.implied_bounds, &mut self.unifier)
    }

    pub(super) fn generalization(&mut self, span: Span) -> Generalization<'_> {
        Generalization::new(&mut self.unifier, &mut self.generics, span)
    }

    pub(super) fn generic_declarations(&mut self) -> GenericDeclarations<'_> {
        GenericDeclarations::new(&mut self.generics, &mut self.unifier)
    }

    pub(super) fn pinnable_variables(&self) -> PinnableVariables<'_> {
        PinnableVariables::new(&self.unifier)
    }

    pub(super) fn defaults_literal_parameters(&self) -> bool {
        self.default_literal_parameters
    }

    pub(super) fn default_literal(&mut self, var: TypeVar, literal: LiteralKind, span: Span) {
        self.generalization(span).default_literal(var, literal);
    }
}
