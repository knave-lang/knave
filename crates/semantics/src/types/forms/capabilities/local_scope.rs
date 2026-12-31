use crate::core::BindingId;
use crate::types::ty::Type;
use crate::types::written_parameters::WrittenExtent;

pub(in crate::types) trait LocalScope {
    fn bind_local(&mut self, binding: BindingId, ty: Type, extent: WrittenExtent);
}
