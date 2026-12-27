use super::crossed_layers::CrossedLayers;
use super::holdings::Holdings;
use super::loan_place::LoanPlace;
use super::passed_holdings::PassedHoldings;
use super::stored_references::StoredReferences;
use crate::source::Span;
use crate::types::TypedArgument;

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

    pub fn place(&self) -> Option<LoanPlace> {
        LoanPlace::of(&self.argument.value)
    }

    pub fn span(&self) -> Span {
        self.argument.value.span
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
