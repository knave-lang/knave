use crate::core::BindingId;
use crate::source::Span;
use crate::types::passing::ParamMode;
use crate::types::ty::Type;

pub trait ModeDemands {
    fn callee_modes(&mut self, callee: BindingId) -> Vec<ParamMode>;

    fn tracks(&self, binding: BindingId) -> bool;

    fn require(&mut self, binding: BindingId, mode: ParamMode, span: Span);

    fn moves_when_owned(&self, ty: &Type) -> bool;
}
