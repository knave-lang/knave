use crate::core::BindingId;
use crate::source::Span;
use crate::types::function_uses::{SitedUse, UseKind};
use crate::types::ty::{GenericId, Type};

#[derive(Clone)]
pub(super) struct CallerStep {
    pub(super) caller: BindingId,
    pub(super) generic: GenericId,
    pub(super) callee: BindingId,
}

pub(super) struct OwnerPass {
    pub(super) callee: BindingId,
    pub(super) passed: Type,
    pub(super) span: Span,
    pub(super) kind: UseKind,
    pub(super) steps: Vec<CallerStep>,
}

impl OwnerPass {
    pub(super) fn to(callee: BindingId, passed: Type, used: &SitedUse) -> Self {
        Self {
            callee,
            passed,
            span: used.span,
            kind: used.kind,
            steps: Vec::new(),
        }
    }

    pub(super) fn through(self, steps: Vec<CallerStep>) -> Self {
        Self { steps, ..self }
    }

    pub(super) fn passed_struct(&self) -> Option<BindingId> {
        match self.passed {
            Type::Named(owner, _) => Some(owner),
            _ => None,
        }
    }

    pub(super) fn struct_then_call_order(&self) -> (Option<BindingId>, usize, usize) {
        let (source, start) = (self.span.source().index(), self.span.range().start);
        (self.passed_struct(), source, start)
    }
}
