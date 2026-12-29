use super::function_frame::FunctionFrame;
use super::inferred_span::{InferredSpan, InferredSpanHolder};
use super::locals::Locals;
use crate::source::Span;

#[derive(Default)]
pub(super) struct BodyScope {
    locals: Locals,
    frame: Option<FunctionFrame>,
    inferring: InferredSpan,
}

impl BodyScope {
    pub(super) fn locals(&self) -> &Locals {
        &self.locals
    }

    pub(super) fn locals_mut(&mut self) -> &mut Locals {
        &mut self.locals
    }

    pub(super) fn frame(&self) -> Option<&FunctionFrame> {
        self.frame.as_ref()
    }

    pub(super) fn is_inside_function(&self) -> bool {
        self.frame.is_some()
    }

    pub(super) fn enter_frame(&mut self, frame: FunctionFrame) -> Option<FunctionFrame> {
        self.frame.replace(frame)
    }

    pub(super) fn restore_frame(&mut self, enclosing: Option<FunctionFrame>) {
        self.frame = enclosing;
    }

    pub(super) fn innermost_span(&self) -> Option<Span> {
        self.inferring.innermost()
    }
}

impl InferredSpanHolder for BodyScope {
    fn inferred_span_mut(&mut self) -> &mut InferredSpan {
        &mut self.inferring
    }
}
