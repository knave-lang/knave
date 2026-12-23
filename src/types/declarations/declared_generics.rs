use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::types::open_literals::SchemeLiterals;
use crate::types::ty::{GenericId, GenericParam};

pub(in crate::types) struct DeclaredGenerics {
    pub(in crate::types) params: FxHashMap<GenericId, GenericParam>,
    pub(in crate::types) associated_types: FxHashMap<GenericId, Rc<str>>,
    pub(in crate::types) literals: SchemeLiterals,
}
