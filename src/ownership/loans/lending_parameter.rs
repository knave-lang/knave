use super::call_site::CallSite;
use super::loan_rules::LoanRules;
use crate::core::{BindingArena, BindingId};
use crate::source::Span;
use crate::types::{
    PassedCall, TypedArgument, TypedBinder, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
};

pub struct LendingParameter {
    pub argument: Span,
    pub parameter: String,
    pub function: String,
}

pub struct LendingParameters<'e> {
    rules: &'e LoanRules<'e>,
    bindings: &'e BindingArena,
    definition: &'e TypedExpr,
}

impl<'e> LendingParameters<'e> {
    pub fn new(
        rules: &'e LoanRules<'e>,
        bindings: &'e BindingArena,
        definition: &'e TypedExpr,
    ) -> Self {
        Self {
            rules,
            bindings,
            definition,
        }
    }

    pub fn taking(&self, borrowed: Span) -> Option<LendingParameter> {
        let mut calls = Vec::new();
        Self::calls_around(self.definition, borrowed, &mut calls);
        (calls.into_iter().rev())
            .map_while(|(call, position)| Some((call, position, self.reaches(call, position)?)))
            .find_map(|(call, position, ())| self.named(call, position))
    }

    fn calls_around(expr: &'e TypedExpr, borrowed: Span, calls: &mut Vec<(PassedCall<'e>, usize)>) {
        if let Some(call) = PassedCall::of(expr)
            && let Some(position) = Self::position_around(call.arguments, borrowed)
        {
            calls.push((call, position));
        }
        for child in expr.children() {
            if child.span.contains(borrowed) {
                Self::calls_around(child, borrowed, calls);
            }
        }
    }

    fn position_around(arguments: &[TypedArgument], borrowed: Span) -> Option<usize> {
        (arguments.iter()).position(|argument| argument.value.span.contains(borrowed))
    }

    fn reaches(&self, call: PassedCall<'e>, position: usize) -> Option<()> {
        let site = CallSite::new(call.callee, call.arguments, self.rules);
        site.lends(position).then_some(())
    }

    fn named(&self, call: PassedCall<'e>, position: usize) -> Option<LendingParameter> {
        let (function, lambda) = self.called(call.callee)?;
        let parameter: &TypedBinder = lambda.params.get(position)?;
        Some(LendingParameter {
            argument: call.arguments[position].value.span,
            parameter: self.name(parameter.binding),
            function: self.name(function),
        })
    }

    fn called(&self, callee: &TypedExpr) -> Option<(BindingId, &'e TypedLambda)> {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => {
                let (_, bound) =
                    (self.definition.let_bindings()).find(|(binder, _)| binder.binding == local)?;
                Some((local, bound.lambda_value()?))
            }
            _ => self.rules.drops().called_function(callee),
        }
    }

    fn name(&self, binding: BindingId) -> String {
        self.bindings.get(binding).name().to_string()
    }
}
