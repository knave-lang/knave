use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::body_held_types::BodyHeldTypes;
use super::checking_facts::CheckingFacts;
use super::literal_state::LiteralState;
use super::macro_origins::MacroOrigins;
use super::problems::MismatchContext;
use super::type_arities::TypeArities;
use crate::core::{BindingId, TypeExpr};
use crate::source::Span;

#[derive(Default)]
pub(super) struct CollectedFacts {
    pub(super) type_arities: TypeArities,
    pub(super) signatures: FxHashMap<BindingId, (TypeExpr, Span)>,
    pub(super) single_field_readers: FxHashMap<BindingId, Rc<str>>,
    pub(super) copy_trait: Option<BindingId>,
    pub(super) synthetic_bindings: FxHashSet<BindingId>,
    pub(super) checking_facts: CheckingFacts,
    pub(super) call_origins: MacroOrigins,
    pub(super) literals: LiteralState,
    pub(super) body_held_types: BodyHeldTypes,
}

impl CollectedFacts {
    pub(super) fn signature_context(&self, binding: BindingId) -> MismatchContext {
        match self.signature_span(binding) {
            Some(signature) => MismatchContext::Signature { signature },
            None => MismatchContext::Plain,
        }
    }

    pub(super) fn signature_span(&self, binding: BindingId) -> Option<Span> {
        self.signatures.get(&binding).map(|(_, span)| *span)
    }
}
