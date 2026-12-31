use super::generic_registry::GenericRegistry;
use super::open_annotations::OpenAnnotations;
use super::reports::Reports;
use super::typing_records::TypingRecords;
use super::unifier::Unifier;
use crate::scope::Phase;

pub(super) struct FinalizerState<'c> {
    pub(super) unifier: &'c mut Unifier,
    pub(super) generics: &'c mut GenericRegistry,
    pub(super) records: &'c mut TypingRecords,
    pub(super) reports: &'c mut Reports,
    pub(super) open_annotations: &'c mut OpenAnnotations,
    pub(super) phase: Phase,
}
