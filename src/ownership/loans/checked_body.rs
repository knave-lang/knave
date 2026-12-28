use super::body_facts::BodyFacts;
use super::body_walk::BodyWalk;
use super::closure::Closure;
use super::escaping_loans::EscapingLoans;
use super::labeled_spans::LabeledSpans;
use super::loan_problems::LoanProblem;
use crate::ownership::owned_values::OwnedValues;
use crate::ownership::parameter_owner::ParameterOwner;
use crate::types::{TypedDefinition, TypedExpr, TypedExprKind, TypedLambda};

pub struct CheckedBody<'p> {
    definition: &'p TypedDefinition,
    form: BodyForm<'p>,
}

enum BodyForm<'p> {
    Function(&'p TypedLambda),
    Closure(&'p TypedLambda),
    Value(&'p TypedExpr),
}

impl<'p> CheckedBody<'p> {
    pub fn of(definition: &'p TypedDefinition) -> Self {
        let form = match &definition.value.kind {
            TypedExprKind::Fn(lambda) => BodyForm::Function(lambda),
            _ => BodyForm::Value(&definition.value),
        };
        Self { definition, form }
    }

    pub fn closure<'c>(&self, closure: &Closure<'c>) -> CheckedBody<'c>
    where
        'p: 'c,
    {
        CheckedBody {
            definition: self.definition,
            form: BodyForm::Closure(closure.lambda()),
        }
    }

    pub fn may_keep_arm_binders(&self) -> bool {
        self.definition.value.lambda_value().is_some()
    }

    pub fn definition(&self) -> &'p TypedDefinition {
        self.definition
    }

    pub fn facts<'w>(&self, walk: BodyWalk<'w>) -> BodyFacts<'w>
    where
        'p: 'w,
    {
        match self.form {
            BodyForm::Function(lambda) => walk.walk_function(self.definition, lambda),
            BodyForm::Closure(lambda) => walk.walk(lambda),
            BodyForm::Value(value) => walk.walk_value(value),
        }
    }

    pub fn escaping(&self, facts: &BodyFacts<'_>, labeled: &LabeledSpans) -> Vec<LoanProblem> {
        let owned = match self.form {
            BodyForm::Function(lambda) => OwnedValues::new(lambda, ParameterOwner::Function),
            BodyForm::Closure(lambda) => OwnedValues::new(lambda, ParameterOwner::Closure),
            BodyForm::Value(_) => return Vec::new(),
        };
        EscapingLoans::new(facts, owned).problems(labeled)
    }
}
