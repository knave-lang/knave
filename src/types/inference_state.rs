use super::assumed_collections::AssumedCollections;
use super::copy::InferredCopies;
use super::generic_registry::GenericRegistry;
use super::implied_bounds::ImpliedBounds;
use super::pinning::LiteralDefaults;
use super::unifier::Unifier;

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
