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
        Self {
            passing: <dyn Passing>::of(argument, parameter, rules),
            passed: PassedValue::of(argument, parameter),
        }
    }
}
