mod binding_access;
mod child_typing;
mod declaration_access;
mod deferral_access;
mod expected_child_typing;
mod fact_access;
mod generic_access;
mod operand_typing;
mod record_access;
mod report_access;
mod scheme_access;
mod scope_access;
mod substitution_access;

use crate::core::BindingArena;
use crate::types::body_scope::BodyScope;
use crate::types::collected_facts::CollectedFacts;
use crate::types::declarations::Declarations;
use crate::types::deferred_decisions::DeferredDecisions;
use crate::types::generic_registry::GenericRegistry;
use crate::types::reports::Reports;
use crate::types::scheme_environment::SchemeEnvironment;
use crate::types::typing_records::TypingRecords;
use crate::types::unifier::Unifier;

pub(in crate::types) struct TypingSession<'s> {
    pub(super) bindings: &'s mut BindingArena,
    pub(super) declarations: &'s Declarations,
    pub(super) unifier: &'s mut Unifier,
    pub(super) generics: &'s mut GenericRegistry,
    pub(super) collected: &'s mut CollectedFacts,
    pub(super) schemes: &'s mut SchemeEnvironment,
    pub(super) deferred: &'s mut DeferredDecisions,
    pub(super) records: &'s mut TypingRecords,
    pub(super) reports: &'s mut Reports,
    pub(super) scope: BodyScope,
}
