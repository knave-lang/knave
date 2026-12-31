use rustc_hash::FxHashMap;

use crate::source::Span;
use crate::types::passing::PassedCallMut;
use crate::types::ty::{Type, TypeVar};
use crate::types::typed::{Borrow, TypedExpr, TypedExprKind};

pub struct PendingBorrow {
    pub var: TypeVar,
    pub argument: Type,
    pub span: Span,
}

pub struct DecidedBorrows {
    decided: FxHashMap<usize, Borrow>,
}

impl DecidedBorrows {
    pub fn new(decided: FxHashMap<usize, Borrow>) -> Self {
        Self { decided }
    }

    pub fn patch(&self, expr: &mut TypedExpr) {
        let arguments = match &mut expr.kind {
            TypedExprKind::Recur(arguments) => Some(arguments.as_mut_slice()),
            kind => PassedCallMut::of(kind).map(|call| call.arguments),
        };
        if let Some(arguments) = arguments {
            for argument in arguments.iter_mut() {
                if let Borrow::Pending(id) = argument.borrow {
                    argument.borrow = self.decided.get(&id).copied().unwrap_or(Borrow::None);
                }
            }
        }
        for child in expr.children_mut() {
            self.patch(child);
        }
    }
}
