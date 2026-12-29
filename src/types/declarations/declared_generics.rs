use rustc_hash::FxHashMap;

use crate::types::generic_registry::{AssociatedTypeNames, GenericOrigins};
use crate::types::ty::{GenericId, GenericParam};

pub(in crate::types) struct DeclaredGenerics {
    pub(in crate::types) params: FxHashMap<GenericId, GenericParam>,
    pub(in crate::types) origins: GenericOrigins,
    pub(in crate::types) associated_types: AssociatedTypeNames,
}
