use crate::types::ty::Type;

pub(in crate::types) struct CollectionItem {
    pub(in crate::types) item: Type,
    pub(in crate::types) collection: Type,
}
