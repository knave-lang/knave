use super::body_facts::BodyFacts;
use super::body_walk::BodyWalk;
use super::loan_rules::LoanRules;
use super::repeated_function::RepeatedFunction;
use crate::core::BindingId;
use crate::ownership::owned_values::OwnedValues;
use crate::ownership::parameter_owner::ParameterOwner;
use crate::source::Span;
use crate::types::{TypedDefinition, TypedExpr, TypedExprKind, TypedLambda};

pub struct CheckedBody<'p> {
    definition: &'p TypedExpr,
    lambda: &'p TypedLambda,
    function: Option<BindingId>,
}

impl<'p> CheckedBody<'p> {
    pub fn of_function(definition: &'p TypedDefinition) -> Option<Self> {
        let TypedExprKind::Fn(lambda) = &definition.value.kind else {
            return None;
        };
        Some(Self {
            definition: &definition.value,
            lambda,
            function: Some(definition.binding),
        })
    }

    pub fn of_closure<'c>(&self, lambda: &'c TypedLambda) -> CheckedBody<'c>
    where
        'p: 'c,
    {
        CheckedBody {
            definition: self.definition,
            lambda,
            function: None,
        }
    }

    pub fn definition(&self) -> &'p TypedExpr {
        self.definition
    }

    pub fn facts<'w>(&self, rules: &'w LoanRules<'w>) -> BodyFacts<'w>
    where
        'p: 'w,
    {
        let walk = BodyWalk::new(rules);
        match self.function {
            Some(function) => walk
                .repeating(RepeatedFunction::of(function, self.lambda))
                .walk(self.lambda),
            None => walk.walk(self.lambda),
        }
    }

    pub fn owned(&self) -> OwnedValues<'p> {
        let owner = match self.function {
            Some(_) => ParameterOwner::Function,
            None => ParameterOwner::Closure,
        };
        OwnedValues::new(self.lambda, owner)
    }

    pub fn locals_holding(&self, borrow: Span) -> impl Iterator<Item = Span> {
        (self.lambda.body.let_bindings())
            .filter(move |(_, value)| value.span.contains(borrow))
            .map(|(local, _)| local.span)
    }
}
