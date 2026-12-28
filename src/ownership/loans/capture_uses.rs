use std::ptr;

use super::capture_use::CaptureUse;
use super::loan_place::LoanPlace;
use super::unevaluated_operands::UnevaluatedOperands;
use super::value_target::ValueTarget;
use crate::core::ReferenceKind;
use crate::ownership::captured_extent::CapturedExtent;
use crate::types::{
    ChangedRoot, PassedCall, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind,
    TypedLambda,
};

#[derive(Default)]
pub struct CaptureUses<'l, 'p> {
    uses: Vec<CaptureUse<'l>>,
    unevaluated: Option<UnevaluatedOperands<'p>>,
}

impl<'l, 'p> CaptureUses<'l, 'p> {
    pub fn in_body_of(lambda: &'l TypedLambda) -> Vec<CaptureUse<'l>> {
        Self::default().found_in(lambda)
    }

    pub fn outside(
        unevaluated: UnevaluatedOperands<'p>,
        lambda: &'l TypedLambda,
    ) -> Vec<CaptureUse<'l>> {
        let outside = Self {
            unevaluated: Some(unevaluated),
            ..Self::default()
        };
        outside.found_in(lambda)
    }

    fn found_in(mut self, lambda: &'l TypedLambda) -> Vec<CaptureUse<'l>> {
        self.collect_block(&lambda.body);
        self.uses
    }

    fn collect_block(&mut self, block: &'l TypedBlock) {
        for item in &block.items {
            match item {
                TypedBodyItem::Let(binder, value) => {
                    let value = value.let_block_value().unwrap_or(value);
                    self.collect_for(ValueTarget::Binder(binder.binding), value);
                }
                TypedBodyItem::Expr(value) => self.collect(value),
            }
        }
    }

    fn collect(&mut self, expr: &'l TypedExpr) {
        self.collect_for(ValueTarget::Value, expr);
    }

    fn collect_for(&mut self, target: ValueTarget<'l>, expr: &'l TypedExpr) {
        if let Some(call) = PassedCall::of(expr) {
            return self.collect_call(&call);
        }
        match &expr.kind {
            TypedExprKind::Borrow(ReferenceKind::Mutable, inner) => self.collect_changed(inner),
            TypedExprKind::Control(TypedControl::Block(block)) => self.collect_block(block),
            _ => self.collect_read(target, expr),
        }
    }

    fn collect_read(&mut self, target: ValueTarget<'l>, expr: &'l TypedExpr) {
        let (read, extent) = CapturedExtent::in_use(expr);
        let Some(place) = LoanPlace::of(read) else {
            return self.collect_children(expr);
        };
        let reads_the_whole = ptr::eq(read, expr);
        self.uses.push(CaptureUse {
            place,
            kind: ReferenceKind::Shared,
            read,
            extent,
            target: if reads_the_whole {
                target
            } else {
                ValueTarget::Value
            },
        });
        if !reads_the_whole {
            let others = expr.children().into_iter();
            others
                .filter(|child| !ptr::eq(*child, read))
                .for_each(|child| self.collect(child));
        }
    }

    fn collect_call(&mut self, call: &PassedCall<'l>) {
        self.collect_for(ValueTarget::Callee, call.callee);
        let parameters = call.callee.ty.parameters().unwrap_or_default();
        for (position, argument) in call.arguments.iter().enumerate() {
            let target = Self::target_in(call.callee, position);
            let found_before = self.uses.len();
            if ChangedRoot::takes_mutably(argument, parameters.get(position)) {
                self.collect_changed(&argument.value);
            } else {
                self.collect_for(target, &argument.value);
            }
            self.forget_unevaluated(found_before, target, &argument.value);
        }
    }

    fn forget_unevaluated(
        &mut self,
        found_before: usize,
        target: ValueTarget<'l>,
        value: &TypedExpr,
    ) {
        let found = &self.uses[found_before..];
        if (self.unevaluated.as_ref())
            .is_some_and(|operands| operands.hold_all_of(found, target, value))
        {
            self.uses.truncate(found_before);
        }
    }

    fn target_in(callee: &'l TypedExpr, position: usize) -> ValueTarget<'l> {
        let parameter = (callee.lambda_value()).and_then(|lambda| lambda.params.get(position));
        match parameter {
            Some(parameter) => ValueTarget::Binder(parameter.binding),
            None => ValueTarget::Operand(callee, position),
        }
    }

    fn collect_changed(&mut self, expr: &'l TypedExpr) {
        match LoanPlace::of(expr) {
            Some(place) => self.uses.push(CaptureUse {
                place,
                kind: ReferenceKind::Mutable,
                read: expr,
                extent: CapturedExtent::Whole,
                target: ValueTarget::Value,
            }),
            None => self.collect(expr),
        }
    }

    fn collect_children(&mut self, expr: &'l TypedExpr) {
        for child in expr.children() {
            self.collect(child);
        }
    }
}
