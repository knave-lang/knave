use rustc_hash::FxHashMap;

use crate::types::declarations::Declarations;
use crate::types::ty::{GenericId, GenericParam};

#[derive(Clone, Copy)]
pub(in crate::types) struct SolverSources<'a> {
    pub(in crate::types) declarations: &'a Declarations,
    pub(in crate::types) generics: &'a FxHashMap<GenericId, GenericParam>,
}
