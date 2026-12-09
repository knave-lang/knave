use rustc_hash::FxHashMap;

use crate::types::traits::TraitTable;
use crate::types::ty::{GenericId, GenericParam};

#[derive(Clone, Copy)]
pub(in crate::types) struct GenericBoundTables<'a> {
    pub(in crate::types) traits: &'a TraitTable,
    pub(in crate::types) generics: &'a FxHashMap<GenericId, GenericParam>,
}
