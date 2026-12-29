use std::collections::BTreeSet;

use super::held_function::HeldFunction;
use super::lent_parameters::LentParameters;
use super::parameter_place::ParameterPlace;
use crate::core::{BindingId, ReferenceKind};
use crate::types::TypedArgument;

pub struct BorrowEdit<'s> {
    pub parameter: BindingId,
    pub borrow: ReferenceKind,
    pub parameters: &'s LentParameters<'s>,
}

impl BorrowEdit<'_> {
    pub fn held_by(&self, taker: ParameterPlace) -> HeldFunction {
        HeldFunction {
            taker,
            lent: BTreeSet::from([self.parameter]),
        }
    }

    pub fn passed_on(
        &self,
        held: &HeldFunction,
        place: ParameterPlace,
        arguments: &[TypedArgument],
    ) -> Option<HeldFunction> {
        let taker = ParameterPlace {
            function: self.parameters.parameter_at(place)?,
            position: held.taker.position,
        };
        let lent = (held.lent_positions(arguments))
            .map(|position| ParameterPlace { position, ..place })
            .filter_map(|lent| self.parameters.parameter_at(lent))
            .chain(self.parameter_of(place.function))
            .collect();
        Some(HeldFunction { taker, lent })
    }

    fn parameter_of(&self, function: BindingId) -> Option<BindingId> {
        let edited = self.parameters.place(self.parameter)?;
        (edited.function == function).then_some(self.parameter)
    }
}
