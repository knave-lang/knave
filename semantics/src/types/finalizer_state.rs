use super::declarations::GenericRegistry;
use super::facts::{Reports, TypingRecords};
use super::open_annotations::OpenAnnotations;
use super::unification::Unifier;

pub(super) struct FinalizerState<'c> {
    pub(super) unifier: &'c mut Unifier,
    pub(super) generics: &'c mut GenericRegistry,
    pub(super) records: &'c mut TypingRecords,
    pub(super) reports: &'c mut Reports,
    pub(super) open_annotations: &'c mut OpenAnnotations,
}
