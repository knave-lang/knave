use rustc_hash::FxHashSet;

use super::captured_reads::{CapturedRead, CapturedReads};
use super::lambda_address::LambdaAddress;
use super::loans::CaptureUses;
use crate::core::{BindingId, ReferenceKind};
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

    pub fn may_change_a_capture(
        &self,
        unchanging: &FxHashSet<BindingId>,
        closures: &[&TypedLambda],
    ) -> bool {
        let captured = CapturedReads::of(self.closure);
        captured.iter().any(|captured| {
            matches!(captured.read.ty, Type::Function(..))
                && !unchanging.contains(&captured.place.root)
        }) || self.changes_any(&captured, closures)
    }

    fn changes_any(&self, captured: &[CapturedRead], closures: &[&TypedLambda]) -> bool {
        let bodies = closures
            .iter()
            .flat_map(|closure| closure.body.expressions());
        CaptureUses::in_expressions(bodies.chain(self.later_expressions()))
            .iter()
            .filter(|used| used.kind == ReferenceKind::Mutable)
            .any(|changed| {
                (captured.iter()).any(|captured| captured.place.root == changed.place.root())
            })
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

    fn later_expressions(&self) -> impl Iterator<Item = &'p TypedExpr> + use<'p> {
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
            TypedExprKind::Call(callee, arguments)
                if let TypedExprKind::Fn(inlined) = &callee.kind =>
            {
                let passed = arguments.iter().map(|argument| &argument.value);
                (inlined.body.expressions().chain(passed))
                    .all(|inner| self.only_inside_closures(inner))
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
