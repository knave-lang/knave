use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::checking_facts::CheckingFacts;
use crate::core::{BindingId, TypeExpr};
use crate::source::Span;
use crate::types::declarations::TypeArities;
use crate::types::facts::MacroOrigins;
use crate::types::field_copies::CopyContext;
use crate::types::literals::LiteralState;
use crate::types::typed::BodyHeldTypes;

#[derive(Default)]
pub(in crate::types) struct CollectedFacts {
    pub(in crate::types) type_arities: TypeArities,
    pub(in crate::types) signatures: FxHashMap<BindingId, (TypeExpr, Span)>,
    pub(in crate::types) single_field_readers: FxHashMap<BindingId, Rc<str>>,
    pub(in crate::types) copy_trait: Option<BindingId>,
    pub(in crate::types) synthetic_bindings: FxHashSet<BindingId>,
    pub(in crate::types) checking_facts: CheckingFacts,
    pub(in crate::types) call_origins: MacroOrigins,
    pub(in crate::types) literals: LiteralState,
    pub(in crate::types) body_held_types: BodyHeldTypes,
    pub(in crate::types) copies: CopyContext,
}
