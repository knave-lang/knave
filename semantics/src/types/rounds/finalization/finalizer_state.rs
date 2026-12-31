use crate::types::declarations::GenericRegistry;
use crate::types::facts::{Reports, TypingRecords};
use crate::types::rounds::OpenAnnotations;
use crate::types::unification::Unifier;

pub(in crate::types) struct FinalizerState<'c> {
    pub(in crate::types) unifier: &'c mut Unifier,
    pub(in crate::types) generics: &'c mut GenericRegistry,
    pub(in crate::types) records: &'c mut TypingRecords,
    pub(in crate::types) reports: &'c mut Reports,
    pub(in crate::types) open_annotations: &'c mut OpenAnnotations,
}
