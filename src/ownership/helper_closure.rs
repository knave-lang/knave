use rustc_hash::FxHashSet;

use super::captured_reads::CapturedReads;
use super::lambda_address::LambdaAddress;
use crate::core::BindingId;
use crate::types::{
    PassedCall, Type, TypedBodyItem, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
};

pub struct HelperClosure<'p> {
    pub binding: BindingId,
    pub closure: &'p TypedLambda,
    pub later: &'p [TypedBodyItem],
}

impl<'p> HelperClosure<'p> {
    pub fn is_followed_by_a_use_of(&self, local: BindingId) -> bool {
        self.later_expressions()
            .any(|expr| expr.mentions_local(local))
    }

    pub fn captures_any(&self, locals: &FxHashSet<BindingId>) -> bool {
        CapturedReads::of(self.closure)
            .iter()
            .any(|captured| locals.contains(&captured.place.root))
    }

    pub fn calls_only(&self, functions: &FxHashSet<BindingId>) -> bool {
        CapturedReads::of(self.closure)
            .iter()
            .filter(|captured| matches!(captured.read.ty, Type::Function(..)))
            .all(|captured| functions.contains(&captured.place.root))
    }

    pub fn calling_closures(&self) -> Option<Vec<LambdaAddress>> {
        let mut calls = HelperCalls {
            helper: self.binding,
            callers: Vec::new(),
        };
        self.later_expressions()
            .all(|expr| calls.only_inside_closures(expr))
            .then_some(calls.callers)
    }

    pub fn later_expressions(&self) -> impl Iterator<Item = &'p TypedExpr> + use<'p> {
        self.later.iter().map(TypedBodyItem::expr)
    }
}

struct HelperCalls {
    helper: BindingId,
    callers: Vec<LambdaAddress>,
}

impl HelperCalls {
    fn only_inside_closures(&mut self, expr: &TypedExpr) -> bool {
        match &expr.kind {
            TypedExprKind::Fn(closure) if expr.mentions_local(self.helper) => {
                self.callers.push(LambdaAddress::of(closure));
                closure
                    .body
                    .expressions()
                    .all(|inner| self.only_called_in(inner))
            }
            _ => {
                !self.is_helper(expr)
                    && expr
                        .children()
                        .into_iter()
                        .all(|child| self.only_inside_closures(child))
            }
        }
    }

    fn only_called_in(&self, expr: &TypedExpr) -> bool {
        match PassedCall::of(expr) {
            Some(call) if self.is_helper(call.callee) => call
                .arguments
                .iter()
                .all(|argument| self.only_called_in(&argument.value)),
            _ => {
                !self.is_helper(expr)
                    && expr
                        .children()
                        .into_iter()
                        .all(|child| self.only_called_in(child))
            }
        }
    }

    fn is_helper(&self, expr: &TypedExpr) -> bool {
        matches!(expr.kind, TypedExprKind::Leaf(TypedLeaf::Local(local)) if local == self.helper)
    }
}
