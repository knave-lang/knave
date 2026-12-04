use crate::types::collection::Collection;
use crate::types::collection_item::CollectionItem;
use crate::types::ty::Type;

pub(in crate::types) trait CollectionLookups {
    fn collection_of(&self, ty: &Type) -> Option<Collection>;
    fn collection_of_referent(&self, ty: &Type) -> Option<Collection>;
    fn resolved_collection_item(&self, ty: &Type) -> Option<CollectionItem>;
}
