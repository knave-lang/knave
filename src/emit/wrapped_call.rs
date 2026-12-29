use super::atomic_code::AtomicCode;
use super::fragment::Code;
use crate::types::{TypedExpr, TypedExprKind};

pub(super) struct WrappedCall;

impl WrappedCall {
    pub(super) fn located_atom(value: &TypedExpr, code: Code) -> Code {
        AtomicCode::of(Self::located(value, code))
    }

    pub(super) fn located(value: &TypedExpr, code: Code) -> Code {
        match value.kind {
            TypedExprKind::Call(..) => code.spanned(value.span),
            _ => code,
        }
    }
}
