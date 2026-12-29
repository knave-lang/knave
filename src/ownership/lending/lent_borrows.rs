use super::borrow_obstacles::BorrowObstacles;
use super::lent_parameter::{Lender, LentParameter};
use super::lent_parameters::LentParameters;
use super::mutable_places::MutablePlaces;
use crate::core::{BindingId, ReferenceKind};
use crate::ownership::mutation::ChangedValues;
use crate::types::DefinitionTable;

pub struct LentBorrows<'p> {
    parameters: LentParameters<'p>,
    definitions: &'p DefinitionTable<'p>,
    obstacles: BorrowObstacles,
}

impl<'p> LentBorrows<'p> {
    pub fn new(
        parameters: LentParameters<'p>,
        definitions: &'p DefinitionTable<'p>,
        obstacles: BorrowObstacles,
    ) -> Self {
        Self {
            parameters,
            definitions,
            obstacles,
        }
    }

    pub fn parameters(&self) -> &LentParameters<'p> {
        &self.parameters
    }

    pub fn of_lender(&self, lender: &Lender, lent: &LentParameter) -> Option<ReferenceKind> {
        if self.obstacles.block(lender, lent, &self.parameters) {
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

    fn is_changed(&self, parameter: BindingId) -> bool {
        (self.parameters.place(parameter))
            .and_then(|place| self.definitions.definition(place.function))
            .and_then(|definition| definition.with_lambda())
            .is_some_and(|(definition, lambda)| {
                ChangedValues::of(lambda, definition.binding).is_changed(parameter)
            })
    }
}
