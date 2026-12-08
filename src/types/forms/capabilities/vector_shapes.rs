use crate::types::ty::Type;

pub(in crate::types) trait VectorShapes {
    fn nested_vector_of(&self, depth: usize, element: &Type) -> Type;
}
