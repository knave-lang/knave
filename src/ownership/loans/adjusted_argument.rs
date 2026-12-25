use super::argument_passing::Passing;
use super::loan_rules::LoanRules;
use super::passed_value::PassedValue;
use crate::ownership::kept_borrows::CopiedReferences;
use crate::types::{Type, TypedArgument};

#[derive(Clone, Copy)]
pub struct AdjustedArgument<'w> {
    pub passed: PassedValue<'w>,
    pub passing: &'static dyn Passing,
}

#[derive(Clone, Copy)]
pub struct ArgumentAdjuster<'r, 'p> {
    pub rules: &'r LoanRules<'p>,
    pub copied: CopiedReferences,
}

impl ArgumentAdjuster<'_, '_> {
    pub fn adjusted<'w>(
        &self,
        argument: &'w TypedArgument,
        parameter: Option<&Type>,
    ) -> AdjustedArgument<'w> {
        let passed = PassedValue::of(argument, self.coerced_to(parameter));
        let loses_a_loan =
            self.copied == CopiedReferences::LoseTheirLoans && passed.drops_a_reference();
        let passing = if loses_a_loan {
            <dyn Passing>::without_references(passed, self.rules)
        } else {
            <dyn Passing>::of(argument, parameter, self.rules)
        };
        AdjustedArgument { passed, passing }
    }

    fn coerced_to<'t>(&self, parameter: Option<&'t Type>) -> Option<&'t Type> {
        parameter.filter(|_| self.copied == CopiedReferences::LoseTheirLoans)
    }
}
