use super::bounds::ImpliedBounds;
use super::collected_facts::CollectedFacts;
use super::declarations::Declarations;
use super::deferred_decisions::DeferredDecisions;
use super::generic_registry::GenericRegistry;
use super::reports::Reports;
use super::typing_records::TypingRecords;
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
