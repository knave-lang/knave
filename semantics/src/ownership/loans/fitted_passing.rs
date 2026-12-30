use super::argument_passing::{PassedArgument, Passing};
use super::holdings::Holdings;
use super::lender::Lender;
use super::lent_extent::LentExtent;
use super::loan_rules::LoanRules;
use super::passed_holdings::PassedHoldings;
use super::place_holdings::PlaceHoldings;
use super::taken_parameter::TakenParameter;
use crate::ownership::loan_slots::{SlotLinks, SlotMove};
use crate::types::{Borrow, Type, TypedArgument};

pub struct FittedPassing<'w> {
    argument: &'w TypedArgument,
    passing: &'static dyn Passing,
    extent: LentExtent,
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
        let coerced = Self::outer_references_coerced_away(argument, parameter.ty()).min(hidden);
        let onto_the_shown_type = rules.values().onto_the_shown_type(hidden - coerced);
        Self {
            argument,
            passing,
            extent: LentExtent::of_argument(argument, rules.values().fields()),
            layers_taken_off,
            onto_the_parameter: Self::beneath_references(coerced, onto_the_shown_type),
        }
    }

    fn outer_references_coerced_away(argument: &TypedArgument, parameter: Option<&Type>) -> usize {
        let coerces = argument.borrow == Borrow::Passthrough
            && parameter.is_some_and(|parameter| !parameter.is_reference())
            && Self::ends_in_a_shared_borrow(&argument.value.ty);
        if coerces {
            argument.value.ty.depth_of_references_and_muts() - 1
        } else {
            0
        }
    }

    fn ends_in_a_shared_borrow(ty: &Type) -> bool {
        match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) if inner.is_reference() => {
                Self::ends_in_a_shared_borrow(inner)
            }
            _ => matches!(ty, Type::Ref(..)),
        }
    }

    fn beneath_references(count: usize, links: SlotLinks) -> SlotLinks {
        let to_the_referent = SlotLinks::from(SlotMove::TO_THE_REFERENT);
        (0..count).fold(links, |links, _| to_the_referent.then(&links))
    }

    pub fn already_coerced(self) -> Self {
        Self {
            layers_taken_off: 0,
            ..self
        }
    }

    pub fn argument(&self) -> &'w TypedArgument {
        self.argument
    }

    pub fn takes_the_place(&self) -> bool {
        self.passing.takes_the_place()
    }

    pub fn pass(
        &self,
        (held, temporary): (PlaceHoldings, Holdings),
        lender: &mut Lender<'_>,
    ) -> PassedHoldings {
        let argument =
            PassedArgument::new((self.argument, self.extent), self.layers_taken_off, held)
                .lending(temporary);
        (self.passing.pass(argument, lender)).moved(&self.onto_the_parameter)
    }
}
