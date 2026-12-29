use super::walked_key::WalkedKey;
use crate::types::fields::AccessPath;
use crate::types::ty::Type;

pub(in crate::types) struct WalkedPath<'e> {
    pub(in crate::types) access: AccessPath<WalkedKey<'e>>,
    pub(in crate::types) item: Type,
}
