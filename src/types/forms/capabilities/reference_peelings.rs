use crate::types::ty::Type;

pub(in crate::types) trait ReferencePeelings {
    fn peel_references(&self, value: &Type) -> Type;
}
