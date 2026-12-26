use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{
    PassedCall, TypedArgument, TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLambda, TypedMatch, TypedPattern,
};

#[derive(Default)]
pub struct BorrowFlows<'e> {
    pub bindings: Vec<BoundValue<'e>>,
    pub calls: Vec<&'e TypedExpr>,
    pub locals: FxHashSet<BindingId>,
    pub parameters: FxHashSet<BindingId>,
    pub early_returns: Vec<&'e TypedExpr>,
}

pub enum BoundValue<'e> {
    Name(&'e TypedBinder, &'e TypedExpr),
    Argument(&'e TypedBinder, &'e TypedArgument),
    Pattern(&'e TypedPattern, &'e TypedExpr),
}

impl<'e> BorrowFlows<'e> {
    pub fn within(block: &'e TypedBlock) -> Self {
        let mut search = FlowSearch::default();
        search.block(block);
        search.found
    }

    pub fn within_definition(definition: &'e TypedExpr) -> Self {
        if let TypedExprKind::Fn(lambda) = &definition.kind {
            return Self::within_called(lambda);
        }
        let mut search = FlowSearch::default();
        search.expr(definition);
        search.found
    }

    pub fn within_closure(lambda: &'e TypedLambda) -> Self {
        let mut found = Self::within_called(lambda);
        let parameters = lambda.params.iter().map(|parameter| parameter.binding);
        found.parameters.extend(parameters);
        found
    }

    pub fn within_called(lambda: &'e TypedLambda) -> Self {
        let mut search = FlowSearch::default();
        let parameters = lambda.params.iter().map(|parameter| parameter.binding);
        search.found.locals.extend(parameters);
        search.body(lambda);
        search.found
    }
}

#[derive(Default)]
struct FlowSearch<'e> {
    found: BorrowFlows<'e>,
    parameters: &'e [TypedBinder],
}

impl<'e> FlowSearch<'e> {
    fn block(&mut self, block: &'e TypedBlock) {
        for item in &block.items {
            match item {
                TypedBodyItem::Let(binder, value) => {
                    self.bind(binder, value);
                    self.expr(value);
                }
                TypedBodyItem::Expr(expr) => self.expr(expr),
            }
        }
    }

    fn bind(&mut self, binder: &'e TypedBinder, value: &'e TypedExpr) {
        self.found.locals.insert(binder.binding);
        self.found.bindings.push(BoundValue::Name(binder, value));
    }

    fn expr(&mut self, expr: &'e TypedExpr) {
        match &expr.kind {
            TypedExprKind::Control(TypedControl::Block(block)) => self.block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.matching(matched),
            TypedExprKind::Fn(lambda) => self.inner_function(lambda),
            TypedExprKind::Try { value, .. } => {
                self.found.early_returns.push(value);
                self.expr(value);
            }
            TypedExprKind::Call(callee, arguments)
                if let Some(lambda) = TypedLambda::inlinable_literal(callee) =>
            {
                self.bind_parameters(&lambda.params, arguments);
                self.body(lambda);
            }
            TypedExprKind::Recur(arguments) => self.bind_parameters(self.parameters, arguments),
            _ => {
                self.found.calls.extend(PassedCall::of(expr).map(|_| expr));
                (expr.children().into_iter()).for_each(|child| self.expr(child));
            }
        }
    }

    fn inner_function(&mut self, lambda: &'e TypedLambda) {
        let parameters = lambda.params.iter().map(|parameter| parameter.binding);
        self.found.parameters.extend(parameters);
        let returns = self.found.early_returns.len();
        self.body(lambda);
        self.found.early_returns.truncate(returns);
    }

    fn body(&mut self, lambda: &'e TypedLambda) {
        let outer = std::mem::replace(&mut self.parameters, &lambda.params);
        self.block(&lambda.body);
        self.parameters = outer;
    }

    fn matching(&mut self, matched: &'e TypedMatch) {
        self.expr(&matched.value);
        for arm in &matched.arms {
            let names = arm.pattern.binders().into_iter();
            self.found.locals.extend(names.map(|name| name.binding));
            let value = BoundValue::Pattern(&arm.pattern, &matched.value);
            self.found.bindings.push(value);
            self.block(&arm.body);
        }
    }

    fn bind_parameters(&mut self, parameters: &'e [TypedBinder], arguments: &'e [TypedArgument]) {
        for (parameter, argument) in parameters.iter().zip(arguments) {
            self.found.locals.insert(parameter.binding);
            (self.found.bindings).push(BoundValue::Argument(parameter, argument));
            self.expr(&argument.value);
        }
    }
}
