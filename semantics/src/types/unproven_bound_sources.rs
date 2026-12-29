use super::declarations::Declarations;
use super::display::TypeDisplay;
use super::projection_check::ProjectionCheck;
use super::signature_names::SignatureNames;
use super::unifier::Unifier;
use crate::core::BindingArena;

pub(super) struct UnprovenBoundSources<'a> {
    pub(super) declarations: &'a Declarations,
    pub(super) bindings: &'a BindingArena,
    pub(super) unifier: &'a Unifier,
    pub(super) display: TypeDisplay<'a>,
    pub(super) projection_check: &'a ProjectionCheck,
    pub(super) signature_names: SignatureNames<'a>,
}
