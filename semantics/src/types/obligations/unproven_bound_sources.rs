use crate::core::BindingArena;
use crate::types::declarations::Declarations;
use crate::types::schemes::SignatureNames;
use crate::types::traits::ProjectionCheck;
use crate::types::ty::TypeDisplay;
use crate::types::unification::Unifier;

pub(in crate::types) struct UnprovenBoundSources<'a> {
    pub(in crate::types) declarations: &'a Declarations,
    pub(in crate::types) bindings: &'a BindingArena,
    pub(in crate::types) unifier: &'a Unifier,
    pub(in crate::types) display: TypeDisplay<'a>,
    pub(in crate::types) projection_check: &'a ProjectionCheck,
    pub(in crate::types) signature_names: SignatureNames<'a>,
}
