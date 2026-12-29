use super::body_facts::BodyFacts;
use super::body_form::BodyForm;
use super::closure::Closure;
use super::escaping_loans::EscapingLoans;
use super::labeled_spans::LabeledSpans;
use super::loan_problems::LoanProblem;
use crate::ownership::owned_values::OwnedValues;
use crate::ownership::parameter_owner::ParameterOwner;
use crate::types::TypedDefinition;

pub struct CheckedBody<'p> {
    definition: &'p TypedDefinition,
    form: BodyForm<'p>,
}

impl<'p> CheckedBody<'p> {
    pub fn of(definition: &'p TypedDefinition) -> Self {
        Self {
            definition,
            form: BodyForm::from(definition),
        }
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

    pub fn form(&self) -> BodyForm<'p> {
        self.form
    }

    pub fn escaping(&self, facts: &BodyFacts<'_>, labeled: &LabeledSpans) -> Vec<LoanProblem> {
        let owned = match self.form {
            BodyForm::Function(_, lambda) => OwnedValues::new(lambda, ParameterOwner::Function),
            BodyForm::Closure(lambda) => OwnedValues::new(lambda, ParameterOwner::Closure),
            BodyForm::Value(_) => return Vec::new(),
        };
        EscapingLoans::new(facts, owned).problems(labeled)
    }
}
