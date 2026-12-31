use super::bounds::ImpliedBounds;
use super::declarations::{Declarations, GenericRegistry};
use super::deferred_decisions::DeferredDecisions;
use super::facts::{CollectedFacts, Reports, TypingRecords};
use crate::core::BindingArena;

pub(super) struct CheckedProgramOwners {
    pub(super) bindings: BindingArena,
    pub(super) declarations: Declarations,
    pub(super) collected: CollectedFacts,
    pub(super) generics: GenericRegistry,
    pub(super) implied_bounds: ImpliedBounds,
    pub(super) deferred: DeferredDecisions,
    pub(super) records: TypingRecords,
    pub(super) reports: Reports,
}
