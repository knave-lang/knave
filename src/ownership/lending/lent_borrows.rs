use super::lent_parameter::{Lender, LentParameter};
use super::lent_parameters::LentParameters;
use super::mutable_places::MutablePlaces;
use super::passing_parameters::PassingParameters;
use super::returned_captures::ReturnedCaptures;
use crate::core::{BindingId, ReferenceKind};
use crate::ownership::mutation::ChangedValues;
use crate::types::DefinitionTable;

pub struct LentBorrows<'p> {
    parameters: LentParameters<'p>,
    definitions: &'p DefinitionTable<'p>,
    returned: ReturnedCaptures,
}

impl<'p> LentBorrows<'p> {
    pub fn new(
        parameters: LentParameters<'p>,
        definitions: &'p DefinitionTable<'p>,
        returned: ReturnedCaptures,
    ) -> Self {
        Self {
            parameters,
            definitions,
            returned,
        }
    }

    pub fn parameters(&self) -> &LentParameters<'p> {
        &self.parameters
    }

    pub fn of_lender(&self, lender: &Lender, lent: &LentParameter) -> Option<ReferenceKind> {
        if self.is_kept_by_a_returned_closure(lender.parameter) {
            return None;
        }
        let borrow = if self.is_changed(lender.parameter) {
            lent.mutable_borrow()?
        } else {
            lent.borrow()?
        };
        let is_accepted =
            borrow == ReferenceKind::Shared || MutablePlaces::new(&self.parameters).reach(lender);
        is_accepted.then_some(borrow)
    }

    pub fn once_lent(&self, parameter: BindingId, lent: &LentParameter) -> ReferenceKind {
        let lends_mutably = (lent.lenders.iter())
            .any(|lender| self.of_lender(lender, lent) == Some(ReferenceKind::Mutable));
        if lends_mutably || self.is_changed(parameter) {
            ReferenceKind::Mutable
        } else {
            ReferenceKind::Shared
        }
    }

    fn is_kept_by_a_returned_closure(&self, parameter: BindingId) -> bool {
        (self.returned).hold_any_of(&PassingParameters::up_to(&self.parameters, parameter))
    }

    fn is_changed(&self, parameter: BindingId) -> bool {
        (self.parameters.place(parameter))
            .and_then(|place| self.definitions.definition(place.function))
            .and_then(|definition| definition.with_lambda())
            .is_some_and(|(definition, lambda)| {
                ChangedValues::of(lambda, definition.binding).is_changed(parameter)
            })
    }
}
