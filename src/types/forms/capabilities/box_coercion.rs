use crate::core::BindingId;
use crate::source::Span;
use crate::types::ty::Type;

pub(in crate::types) trait BoxCoercion {
    fn require_boxed_trait(&mut self, trait_binding: BindingId, boxed: &Type, span: Span);
}
