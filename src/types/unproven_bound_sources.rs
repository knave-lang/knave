use super::declarations::Declarations;
use super::display::TypeDisplay;
use super::field_copies::CopiedCalls;
use super::projection_check::ProjectionCheck;
use super::signature_names::SignatureNames;
use super::ty::GenericId;
use super::unifier::Unifier;
use crate::core::{BindingArena, BindingId};

pub(super) struct UnprovenBoundSources<'a> {
    pub(super) declarations: &'a Declarations,
    pub(super) bindings: &'a BindingArena,
    pub(super) unifier: &'a Unifier,
    pub(super) display: TypeDisplay<'a>,
    pub(super) projection_check: &'a ProjectionCheck,
    pub(super) signature_names: SignatureNames<'a>,
    pub(super) open_group: &'a [BindingId],
    pub(super) copied_calls: &'a CopiedCalls,
}

impl UnprovenBoundSources<'_> {
    pub(super) fn are_inferred_for_copies(&self, generic: GenericId) -> bool {
        self.copied_calls.serve_any(self.open_group) && !self.signature_names.state(generic)
    }
}
