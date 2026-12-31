use rustc_hash::FxHashSet;

use crate::core::{BindingArena, BindingId};
use crate::diagnostic::Diagnostics;
use crate::types::declarations::Declarations;
use crate::types::generic_registry::GenericRegistry;
use crate::types::unification::Unifier;

pub(in crate::types) struct DerivePassSources<'a> {
    pub(in crate::types) declarations: &'a mut Declarations,
    pub(in crate::types) bindings: &'a BindingArena,
    pub(in crate::types) generics: &'a mut GenericRegistry,
    pub(in crate::types) unifier: &'a mut Unifier,
    pub(in crate::types) changed_structs: &'a FxHashSet<BindingId>,
    pub(in crate::types) diagnostics: &'a mut Diagnostics,
}
