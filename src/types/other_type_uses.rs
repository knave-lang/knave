use super::ty::Type;
use super::typed::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};
use crate::core::BindingId;
use crate::source::Span;

pub(super) struct OtherTypeUses {
    function: BindingId,
    default: Type,
}

impl OtherTypeUses {
    pub(super) fn new(function: BindingId, default: Type) -> Self {
        Self { function, default }
    }

    pub(super) fn mismatch_spans(&self, typed: &TypedProgram) -> Vec<Span> {
        let mut spans = Vec::new();
        for definition in typed.modules.iter().flat_map(|module| &module.definitions) {
            self.collect(&definition.value, &mut spans);
        }
        spans
    }

    fn collect(&self, expr: &TypedExpr, spans: &mut Vec<Span>) {
        if self.is_other_type_use(expr) || self.holds_other_type_use(expr) {
            spans.push(expr.span);
        }
        for child in expr.children() {
            self.collect(child, spans);
        }
    }

    fn holds_other_type_use(&self, expr: &TypedExpr) -> bool {
        let TypedExprKind::Call(_, arguments) = &expr.kind else {
            return false;
        };
        arguments
            .iter()
            .any(|argument| self.is_other_type_use(&argument.value))
    }

    fn is_other_type_use(&self, expr: &TypedExpr) -> bool {
        let TypedExprKind::Call(callee, _) = &expr.kind else {
            return false;
        };
        let calls_function = matches!(
            callee.kind,
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) if binding == self.function
        );
        calls_function && expr.ty != self.default
    }
}
