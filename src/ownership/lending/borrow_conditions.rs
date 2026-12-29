use rustc_hash::FxHashSet;

use super::borrow_edit::BorrowEdit;
use super::borrowed_calls::BorrowedCalls;
use super::function_value_names::FunctionValueNames;
use super::lent_parameter::Lender;
use super::lent_parameters::LentParameters;
use super::mutable_places::MutablePlaces;
use super::parameter_place::ParameterPlace;
use super::passing_parameters::PassingParameters;
use super::returned_captures::ReturnedCaptures;
use crate::core::{BindingId, ReferenceKind};
use crate::types::TypedProgram;

pub struct BorrowConditions<'p> {
    returned: ReturnedCaptures,
    values: FunctionValueNames,
    calls: BorrowedCalls<'p>,
}

impl<'p> BorrowConditions<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self {
            returned: ReturnedCaptures::of(program),
            values: FunctionValueNames::of(program),
            calls: BorrowedCalls::of(program),
        }
    }

    pub fn hold(&self, lender: &Lender, edit: &BorrowEdit<'_>) -> bool {
        let passing = PassingParameters::up_to(edit.parameters, lender.parameter);
        let holders = Self::holders(lender, edit.parameters);
        let functions = holders.iter().map(|holder| holder.function);
        let held = holders.iter().map(|holder| edit.held_by(*holder)).collect();
        !self.returned.hold_any_of(&passing)
            && self.are_only_called(passing.iter().copied().chain(functions), edit.parameters)
            && self.calls.take_only_the_lent_value(edit, held)
            && Self::has_a_place_to_borrow(lender, edit)
    }

    fn holders(lender: &Lender, parameters: &LentParameters<'_>) -> FxHashSet<ParameterPlace> {
        (lender.takers.iter())
            .flat_map(|taker| {
                (PassingParameters::up_to(parameters, taker.function).into_iter())
                    .map(|function| ParameterPlace { function, ..*taker })
            })
            .collect()
    }

    fn are_only_called(
        &self,
        mut parameters: impl Iterator<Item = BindingId>,
        places: &LentParameters<'_>,
    ) -> bool {
        parameters.all(|parameter| {
            (places.place(parameter)).is_some_and(|place| !self.values.include(place.function))
        })
    }

    fn has_a_place_to_borrow(lender: &Lender, edit: &BorrowEdit<'_>) -> bool {
        match edit.borrow {
            ReferenceKind::Shared => true,
            ReferenceKind::Mutable => MutablePlaces::new(edit.parameters).reach(lender),
        }
    }
}
