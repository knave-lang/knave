use crate::types::ty::Type;

pub(in crate::types) trait IteratorItems {
    fn iterator_item<'t>(&self, ty: &'t Type) -> Option<&'t Type>;
}
