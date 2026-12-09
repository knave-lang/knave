use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::types::ty::{GenericId, GenericParam};
use crate::types::unifier::LiteralKind;

pub(in crate::types) struct DeclaredGenerics {
    pub(in crate::types) params: FxHashMap<GenericId, GenericParam>,
    pub(in crate::types) associated_types: FxHashMap<GenericId, Rc<str>>,
    pub(in crate::types) literals: FxHashMap<GenericId, LiteralKind>,
}
