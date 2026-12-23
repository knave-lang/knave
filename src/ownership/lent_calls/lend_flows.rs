use super::call_arguments::CallArguments;
use super::held_lends::HeldLends;
use super::holding_locals::{HoldingLocal, HoldingLocals};
use super::lent_arguments::LentArguments;
use crate::core::BindingId;
use crate::ownership::built_temporary::BuiltTemporary;
use crate::ownership::definitions::LocalDefinitions;
use crate::ownership::lambda_address::LambdaAddress;
use crate::ownership::loans::CaptureUses;
use crate::ownership::regions::KeepingTypes;
use crate::ownership::result_ties::ResultTies;
use crate::types::{
    PassedCall, Type, TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLambda, TypedLeaf, TypedMatch, TypedStructExpr,
};

pub struct LendFlows<'r, 'p> {
    lent: &'r LentArguments<'r, 'p>,
    ties: &'r ResultTies<'p>,
    locals: HoldingLocals<'p>,
}

impl<'r, 'p> LendFlows<'r, 'p> {
    pub fn within(
        lambda: &'p TypedLambda,
        lent: &'r LentArguments<'r, 'p>,
        ties: &'r ResultTies<'p>,
    ) -> Self {
        let mut flows = Self {
            lent,
            ties,
            locals: HoldingLocals::default(),
        };
        flows.settle(lambda);
        flows
    }

    pub fn locals(&self) -> impl Iterator<Item = &HoldingLocal<'p>> {
        self.locals.iter()
    }

    pub fn held_by(&self, expr: &'p TypedExpr) -> HeldLends<'p> {
        if !self.ties.keep_a_borrow(&expr.ty) {
            return HeldLends::default();
        }
        let held = self.held_through(expr);
        if self.ties.may_keep_a_closure(&expr.ty) {
            held
        } else {
            held.without_closures()
        }
    }

    fn held_through(&self, expr: &'p TypedExpr) -> HeldLends<'p> {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.locals.held_by(*binding),
            TypedExprKind::Fn(lambda) => self.held_by_closure(lambda),
            TypedExprKind::Control(control) => (BuiltTemporary::branch_values(control).into_iter())
                .map(|value| self.held_by(value))
                .fold(HeldLends::default(), HeldLends::merged),
            _ => self.held_by_parts(expr),
        }
    }

    fn held_by_closure(&self, lambda: &'p TypedLambda) -> HeldLends<'p> {
        let own = LocalDefinitions::default().of(lambda);
        let captures = (CaptureUses::in_body_of(lambda).iter())
            .any(|captured| !own.contains(&captured.place.root()));
        let held = if captures {
            (lambda.body.expressions())
                .map(|expr| self.held_anywhere_in(expr))
                .fold(HeldLends::default(), HeldLends::merged)
        } else {
            HeldLends::default()
        };
        held.within(LambdaAddress::of(lambda))
    }

    fn held_anywhere_in(&self, expr: &'p TypedExpr) -> HeldLends<'p> {
        let held = match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.locals.held_by(*binding),
            _ => self.lent_by_call(expr),
        };
        (expr.children().into_iter())
            .map(|child| self.held_anywhere_in(child))
            .fold(held, HeldLends::merged)
    }

    fn lent_by_call(&self, expr: &'p TypedExpr) -> HeldLends<'p> {
        PassedCall::of(expr)
            .map(|call| self.lent.of(&call))
            .unwrap_or_default()
    }

    fn held_by_parts(&self, expr: &'p TypedExpr) -> HeldLends<'p> {
        let held = (expr.children().into_iter())
            .map(|child| self.held_by(child))
            .fold(self.lent_by_call(expr), HeldLends::merged);
        let held = match self.called_function(expr) {
            Some(called) if !held.closures.is_empty() => held.within(called),
            _ => held,
        };
        HeldLends {
            hides_its_borrow: held.hides_its_borrow || Self::hides_its_borrow(expr),
            ..held
        }
    }

    fn called_function(&self, expr: &'p TypedExpr) -> Option<LambdaAddress> {
        let callee = PassedCall::of(expr)?.callee;
        let definition = self.lent.called_definition(callee)?;
        (definition.value.lambda_value()).map(LambdaAddress::of)
    }

    fn hides_its_borrow(expr: &TypedExpr) -> bool {
        match &expr.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(..)) => {
                matches!(&expr.ty, Type::Ref(_, part) if part.is_reference())
            }
            _ => PassedCall::of(expr).is_some_and(|call| {
                matches!(call.callee.kind, TypedExprKind::Leaf(TypedLeaf::Local(_)))
                    || (call.arguments.iter())
                        .any(|argument| argument.value.lambda_value().is_some())
            }),
        }
    }

    fn settle(&mut self, lambda: &'p TypedLambda) {
        loop {
            let before = self.locals.size();
            self.block(&lambda.body);
            if self.locals.size() == before {
                return;
            }
        }
    }

    fn block(&mut self, block: &'p TypedBlock) {
        for item in &block.items {
            match item {
                TypedBodyItem::Let(binder, value) => {
                    self.expr(value);
                    self.bind(binder, value);
                }
                TypedBodyItem::Expr(value) => self.expr(value),
            }
        }
    }

    fn expr(&mut self, expr: &'p TypedExpr) {
        match &expr.kind {
            TypedExprKind::Fn(lambda) => self.block(&lambda.body),
            TypedExprKind::Control(TypedControl::Block(block)) => self.block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.matched(matched),
            _ => self.parts(expr),
        }
    }

    fn matched(&mut self, matched: &'p TypedMatch) {
        self.expr(&matched.value);
        for arm in &matched.arms {
            for binder in arm.pattern.binders() {
                self.bind(binder, &matched.value);
            }
            self.block(&arm.body);
        }
    }

    fn parts(&mut self, expr: &'p TypedExpr) {
        for child in expr.children() {
            self.expr(child);
        }
        if let TypedExprKind::Assign(assignment) = &expr.kind {
            if let Some(target) = assignment.place().value.field_place() {
                self.store(target.root, &assignment.value().value);
            }
        } else if let Some(call) = PassedCall::of(expr) {
            self.call(&call);
        }
    }

    fn call(&mut self, call: &PassedCall<'p>) {
        for stored in CallArguments::new(self.ties, call).stored() {
            self.store(stored.target, stored.value);
        }
        if let TypedExprKind::Fn(repeated) = &call.callee.kind {
            self.start_loop(repeated, call);
        }
    }

    fn start_loop(&mut self, repeated: &'p TypedLambda, call: &PassedCall<'p>) {
        for (parameter, argument) in repeated.params.iter().zip(call.arguments) {
            self.bind(parameter, &argument.value);
        }
        for next in repeated.body.expressions() {
            self.next_turn(&repeated.params, next);
        }
        for parameter in &repeated.params {
            self.locals.assign_each_turn(parameter.binding);
        }
    }

    fn next_turn(&mut self, parameters: &'p [TypedBinder], expr: &'p TypedExpr) {
        match &expr.kind {
            TypedExprKind::Fn(_) => {}
            TypedExprKind::Recur(arguments) => {
                for (parameter, argument) in parameters.iter().zip(arguments) {
                    self.bind(parameter, &argument.value);
                }
            }
            _ => (expr.children().into_iter()).for_each(|child| self.next_turn(parameters, child)),
        }
    }

    fn bind(&mut self, binder: &'p TypedBinder, value: &'p TypedExpr) {
        let held = self.held_by(value);
        self.locals.bind(binder, held);
    }

    fn store(&mut self, target: BindingId, value: &'p TypedExpr) {
        let held = self.held_by(value);
        self.locals.store(target, held);
    }
}
