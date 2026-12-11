use crate::types::ty::Type;

pub(in crate::types) trait PipelineShapes {
    fn is_pipeline(&self, ty: &Type) -> bool;
}
