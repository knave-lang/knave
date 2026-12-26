use crate::types::collection::Collection;
use crate::types::fields::AccessPath;
use crate::types::ty::Type;

pub(in crate::types) struct WalkedPath {
    pub(in crate::types) access: AccessPath,
    pub(in crate::types) map: Option<Collection>,
    pub(in crate::types) item: Type,
}
