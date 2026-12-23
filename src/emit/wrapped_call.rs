use super::fragment::Code;
use crate::types::{TypedExpr, TypedExprKind};

pub(super) struct WrappedCall;

impl WrappedCall {
    pub(super) fn located_atom(value: &TypedExpr, code: Code) -> Code {
        let located = Self::located(value, code);
        if located.is_atomic() {
            located
        } else {
            located.parenthesized()
        }
    }

    pub(super) fn located(value: &TypedExpr, code: Code) -> Code {
        match value.kind {
            TypedExprKind::Call(..) => code.spanned(value.span),
            _ => code,
        }
    }
}
