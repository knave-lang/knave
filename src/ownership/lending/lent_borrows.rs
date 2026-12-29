use super::borrow_conditions::BorrowConditions;
use super::borrow_edit::BorrowEdit;
use super::lent_parameter::{Lender, LentParameter};
use super::lent_parameters::LentParameters;
use crate::core::{BindingId, ReferenceKind};
use crate::ownership::mutation::ChangedValues;
use crate::types::DefinitionTable;

pub struct LentBorrows<'p> {
    parameters: LentParameters<'p>,
    definitions: &'p DefinitionTable<'p>,
    conditions: BorrowConditions<'p>,
}

impl<'p> LentBorrows<'p> {
    pub fn new(
        parameters: LentParameters<'p>,
        definitions: &'p DefinitionTable<'p>,
        conditions: BorrowConditions<'p>,
    ) -> Self {
        Self {
            parameters,
            definitions,
            conditions,
        }
    }

    pub fn parameters(&self) -> &LentParameters<'p> {
        &self.parameters
    }

    pub fn of_lender(&self, lender: &Lender, lent: &LentParameter) -> Option<ReferenceKind> {
        let borrow = if self.is_changed(lender.parameter) {
            lent.mutable_borrow()?
        } else {
            lent.borrow()?
        };
        let edit = BorrowEdit {
            parameter: lender.parameter,
            borrow,
            parameters: &self.parameters,
        };
        (self.conditions.hold(lender, &edit)).then_some(borrow)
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
