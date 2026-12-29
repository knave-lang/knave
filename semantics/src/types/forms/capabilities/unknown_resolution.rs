use crate::types::ty::Type;

pub(in crate::types) trait UnknownResolution {
    fn resolve(&self, value: &Type) -> Type;
}
