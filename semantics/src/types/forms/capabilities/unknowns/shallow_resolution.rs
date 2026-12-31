use crate::types::ty::Type;

pub(in crate::types) trait ShallowResolution {
    fn shallow(&self, value: &Type) -> Type;
}
