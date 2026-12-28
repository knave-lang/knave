use super::crossed_layers::CrossedLayers;
use super::holdings::Holdings;
use super::lending::Lending;
use super::lent_extent::LentExtent;
use super::loan_kind::LoanKind;
use super::loan_place::LoanPlace;
use super::loan_terms::LoanTerms;
use super::passed_holdings::PassedHoldings;
use super::stored_references::StoredReferences;
use crate::source::Span;
use crate::types::{Borrow, TypedArgument};

pub struct PassedArgument<'a> {
    argument: &'a TypedArgument,
    held: Holdings,
    stored: &'a StoredReferences<'a>,
}

impl<'a> PassedArgument<'a> {
    pub fn new(
        argument: &'a TypedArgument,
        held: Holdings,
        stored: &'a StoredReferences<'a>,
    ) -> Self {
        Self {
            argument,
            held,
            stored,
        }
    }

    pub fn placed(&self) -> Option<(LoanPlace, Span)> {
        let value = &self.argument.value;
        LoanPlace::of(value).map(|place| (place, value.span))
    }

    pub fn lending(&self, kind: &'static dyn LoanKind) -> Option<Lending> {
        let (place, span) = self.placed()?;
        Some(Lending::new(place, kind, span).on(LoanTerms {
            extent: self.lent_extent(),
            ..LoanTerms::default()
        }))
    }

    fn lent_extent(&self) -> LentExtent {
        match self.argument.borrow {
            Borrow::Passthrough | Borrow::Reborrow => LentExtent::Referent,
            _ => LentExtent::Place,
        }
    }

    pub fn borrowed(self) -> PassedHoldings {
        PassedHoldings::kept(
            self.stored
                .held_by_a_borrow_of(&self.argument.value, self.held),
        )
    }

    pub fn into_held(self) -> Holdings {
        self.held
    }

    pub fn copied(self) -> Holdings {
        self.stored.copied_from(&self.argument.value, self.held)
    }

    pub fn collapsed(self) -> Holdings {
        let layers = self
            .argument
            .layers_collapsed_onto_a_shared_reference()
            .unwrap_or_default();
        CrossedLayers::from(layers).dropped_from(self.held)
    }
}
