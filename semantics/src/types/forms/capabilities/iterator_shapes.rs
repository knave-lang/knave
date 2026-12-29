use crate::types::ty::Type;

pub(in crate::types) trait IteratorShapes {
    fn iterator_of(&self, item: Type) -> Type;
}
