use super::argument_passing::Passing;
use super::lender::Lender;
use super::loan_rules::LoanRules;
use super::passed_holdings::PassedHoldings;
use super::passing::PassedArgument;
use super::place_holdings::PlaceHoldings;
use super::taken_parameter::TakenParameter;
use crate::ownership::loan_slots::SlotLinks;
use crate::types::{TypedArgument, TypedExpr};

pub struct FittedPassing<'w> {
    argument: &'w TypedArgument,
    passing: &'static dyn Passing,
    layers_taken_off: usize,
    onto_the_parameter: SlotLinks,
}

impl<'w> FittedPassing<'w> {
    pub fn new(
        argument: &'w TypedArgument,
        parameter: &TakenParameter<'_>,
        rules: &LoanRules<'_>,
    ) -> Self {
        let passing = <dyn Passing>::of(argument, parameter.ty(), rules);
        let layers_taken_off = rules.values().layers_taken_off(argument, parameter.ty());
        let references = argument.value.ty.depth_of_references_and_muts();
        let hidden = parameter.references_hidden(references.saturating_sub(layers_taken_off));
        Self {
            argument,
            passing,
            layers_taken_off,
            onto_the_parameter: rules.values().onto_the_shown_type(hidden),
        }
    }

    pub fn argument(&self) -> &'w TypedArgument {
        self.argument
    }

    pub fn evaluated_value(&self) -> &'w TypedExpr {
        self.passing.evaluated_value(self.argument)
    }

    pub fn takes_the_place(&self) -> bool {
        self.passing.takes_the_place()
    }

    pub fn waits_for_the_call(&self) -> bool {
        self.passing.waits_for_the_call()
    }

    pub fn lends_its_results_as_mut(&self) -> bool {
        self.passing.lends_its_results_as_mut()
    }

    pub fn pass(&self, held: PlaceHoldings, lender: &mut Lender<'_>) -> PassedHoldings {
        let argument = PassedArgument::new(self.argument, self.layers_taken_off, held);
        (self.passing.pass(argument, lender)).moved(&self.onto_the_parameter)
    }
}
