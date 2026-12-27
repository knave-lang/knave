use super::argument_passing::Passing;
use super::loan_rules::LoanRules;
use super::passed_value::PassedValue;
use crate::types::{Type, TypedArgument};

#[derive(Clone, Copy)]
pub struct AdjustedArgument<'w> {
    passed: PassedValue<'w>,
    passing: &'static dyn Passing,
}

impl<'w> AdjustedArgument<'w> {
    pub fn new(
        argument: &'w TypedArgument,
        parameter: Option<&Type>,
        rules: &LoanRules<'_>,
    ) -> Self {
        Self {
            passed: PassedValue::of(argument, parameter),
            passing: <dyn Passing>::of(argument, parameter, rules),
        }
    }

    pub fn passed(&self) -> PassedValue<'w> {
        self.passed
    }

    pub fn passing(&self) -> &'static dyn Passing {
        self.passing
    }
}
