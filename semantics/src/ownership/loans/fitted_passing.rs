use super::argument_passing::{PassedArgument, Passing};
use super::lender::Lender;
use super::loan_rules::LoanRules;
use super::passed_holdings::PassedHoldings;
use super::passing::WrittenBorrow;
use super::place_holdings::PlaceHoldings;
use super::taken_parameter::TakenParameter;
use crate::ownership::loan_slots::SlotLinks;
use crate::types::{TypedArgument, TypedExpr};

pub struct FittedPassing<'w> {
    argument: &'w TypedArgument,
    passing: &'static dyn Passing,
    lent_at_the_call: Option<WrittenBorrow<'w>>,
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
            lent_at_the_call: WrittenBorrow::as_mut(&argument.value)
                .filter(|_| parameter.lends_a_written_mut_at_the_call()),
            layers_taken_off,
            onto_the_parameter: rules.values().onto_the_shown_type(hidden),
        }
    }

    pub fn argument(&self) -> &'w TypedArgument {
        self.argument
    }

    pub fn evaluated_value(&self) -> &'w TypedExpr {
        (self.lent_at_the_call.as_ref()).map_or(&self.argument.value, WrittenBorrow::place)
    }

    pub fn takes_the_place(&self) -> bool {
        self.lent_at_the_call.is_some() || self.passing.takes_the_place()
    }

    pub fn pass(&self, held: PlaceHoldings, lender: &mut Lender<'_>) -> PassedHoldings {
        let held = match &self.lent_at_the_call {
            Some(written) => written.lent(held, lender).into(),
            None => held,
        };
        let argument = PassedArgument::new(self.argument, self.layers_taken_off, held);
        (self.passing.pass(argument, lender)).moved(&self.onto_the_parameter)
    }
}
