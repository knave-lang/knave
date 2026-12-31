use crate::core::BindingArena;
use crate::types::bounds::ImpliedBounds;
use crate::types::declarations::{Declarations, GenericRegistry};
use crate::types::deferred_decisions::DeferredDecisions;
use crate::types::facts::{CollectedFacts, Reports, TypingRecords};

pub(in crate::types) struct CheckedProgramOwners {
    pub(in crate::types) bindings: BindingArena,
    pub(in crate::types) declarations: Declarations,
    pub(in crate::types) collected: CollectedFacts,
    pub(in crate::types) generics: GenericRegistry,
    pub(in crate::types) implied_bounds: ImpliedBounds,
    pub(in crate::types) deferred: DeferredDecisions,
    pub(in crate::types) records: TypingRecords,
    pub(in crate::types) reports: Reports,
}
