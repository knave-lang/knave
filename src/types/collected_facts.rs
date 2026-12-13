use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::checking_facts::CheckingFacts;
use super::literal_state::LiteralState;
use super::macro_origins::MacroOrigins;
use super::type_arities::TypeArities;
use crate::core::{BindingId, TypeExpr};
use crate::source::Span;

pub(super) struct CollectedFacts {
    pub(super) type_arities: TypeArities,
    pub(super) signatures: FxHashMap<BindingId, (TypeExpr, Span)>,
    pub(super) single_field_readers: FxHashMap<BindingId, Rc<str>>,
    pub(super) copy_trait: Option<BindingId>,
    pub(super) synthetic_bindings: FxHashSet<BindingId>,
    pub(super) checking_facts: CheckingFacts,
    pub(super) call_origins: MacroOrigins,
    pub(super) literals: LiteralState,
}

impl Default for CollectedFacts {
    fn default() -> Self {
        Self {
            type_arities: TypeArities::default(),
            signatures: FxHashMap::default(),
            single_field_readers: FxHashMap::default(),
            copy_trait: None,
            synthetic_bindings: FxHashSet::default(),
            checking_facts: CheckingFacts::default(),
            call_origins: MacroOrigins::default(),
            literals: LiteralState::default(),
        }
    }
}
