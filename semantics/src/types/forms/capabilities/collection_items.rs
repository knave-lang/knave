use crate::types::collection_item::CollectionItem;
use crate::types::ty::Type;

pub(in crate::types) trait CollectionItems {
    fn resolved_collection_item(&self, ty: &Type) -> Option<CollectionItem>;
}
