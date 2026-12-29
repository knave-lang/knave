use super::body_facts::BodyFacts;
use super::loan_rules::LoanRules;
use crate::types::TypedLambda;

pub trait LambdaBodies<'w> {
    fn rules(&self) -> &'w LoanRules<'w>;

    fn facts(&self, lambda: &'w TypedLambda) -> BodyFacts<'w>;
}
