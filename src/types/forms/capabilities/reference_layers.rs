use crate::types::ty::Type;

pub(in crate::types) trait ReferenceLayers {
    fn referent(&self, ty: &Type) -> Type;
}
