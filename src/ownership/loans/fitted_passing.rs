use super::argument_passing::{PassedArgument, Passing};
use super::lender::Lender;
use super::loan_rules::LoanRules;
use super::passed_holdings::PassedHoldings;
use super::place_holdings::PlaceHoldings;
use crate::types::{Type, TypedArgument};

pub struct FittedPassing<'w> {
    argument: &'w TypedArgument,
    passing: &'static dyn Passing,
    layers_taken_off: usize,
}

impl<'w> FittedPassing<'w> {
    pub fn new(
        argument: &'w TypedArgument,
        parameter: Option<&Type>,
        rules: &LoanRules<'_>,
    ) -> Self {
        let detail = rules.fields().parts().slots().detail();
        Self {
            argument,
            passing: <dyn Passing>::of(argument, parameter, rules),
            layers_taken_off: detail.layers_taken_off(argument, parameter),
        }
    }

    pub fn argument(&self) -> &'w TypedArgument {
        self.argument
    }

    pub fn takes_the_place(&self) -> bool {
        self.passing.takes_the_place()
    }

    pub fn pass(&self, held: PlaceHoldings, lender: &mut Lender<'_>) -> PassedHoldings {
        let argument = PassedArgument::new(self.argument, self.layers_taken_off, held);
        self.passing.pass(argument, lender)
    }
}
