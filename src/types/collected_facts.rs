use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::body_held_types::BodyHeldTypes;
use super::checking_facts::CheckingFacts;
use super::declarations::Declarations;
use super::literal_state::LiteralState;
use super::macro_origins::MacroOrigins;
use super::type_arities::TypeArities;
use super::typed::TypedDefinition;
use super::unifier::Unifier;
use super::vector_parameters::VectorParameters;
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
    pub(super) fn record_group(
        &mut self,
        group: &[(BindingId, TypedDefinition)],
        declarations: &Declarations,
        unifier: &Unifier,
    ) {
        let definitions = group.iter().map(|(_, definition)| definition);
        for definition in definitions.clone() {
            self.body_held_types.record(definition, unifier);
        }
        let vectors = VectorParameters::new(declarations.types().rust_types(), unifier);
        let vector_modes = &mut self.checking_facts.vector_modes;
        vector_modes.record_group(definitions, &vectors);
    }
}
