use super::argument_passing::Passing;
use super::loan_rules::LoanRules;
use super::passed_value::PassedValue;
use crate::types::{Type, TypedArgument};

#[derive(Clone, Copy)]
pub struct AdjustedArgument<'w> {
    pub passed: PassedValue<'w>,
    pub passing: &'static dyn Passing,
}

impl<'w> AdjustedArgument<'w> {
    pub fn new(
        argument: &'w TypedArgument,
        parameter: Option<&Type>,
        rules: &LoanRules<'_>,
    ) -> Self {
        let passed = PassedValue::of(argument, parameter);
        let passing = if passed.drops_a_reference() {
            <dyn Passing>::without_references(passed, rules)
        } else {
            <dyn Passing>::of(argument, parameter, rules)
        };
        Self { passed, passing }
    }
}
