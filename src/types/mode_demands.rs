use super::passing::ParamMode;
use super::ty::Type;
use crate::core::BindingId;
use crate::source::Span;

pub trait ModeDemands {
    fn callee_modes(&mut self, callee: BindingId) -> Vec<ParamMode>;

    fn tracks(&self, binding: BindingId) -> bool;

    fn require(&mut self, binding: BindingId, mode: ParamMode, span: Span);

    fn moves_when_owned(&self, ty: &Type) -> bool;

    fn moves_out_of_its_owner(&self, part: &Type) -> bool;
}
