use crate::types::collections::Collection;
use crate::types::ty::Type;

pub(in crate::types) trait CollectionLookups {
    fn collection_of(&self, ty: &Type) -> Option<Collection>;
}
