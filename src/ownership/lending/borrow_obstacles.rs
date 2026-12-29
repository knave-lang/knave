use rustc_hash::FxHashSet;

use super::function_value_names::FunctionValueNames;
use super::lent_parameter::{Lender, LentParameter};
use super::lent_parameters::LentParameters;
use super::passing_parameters::PassingParameters;
use super::returned_captures::ReturnedCaptures;
use crate::core::BindingId;
use crate::types::TypedProgram;

pub struct BorrowObstacles {
    returned: ReturnedCaptures,
    values: FunctionValueNames,
}

impl BorrowObstacles {
    pub fn of(program: &TypedProgram) -> Self {
        Self {
            returned: ReturnedCaptures::of(program),
            values: FunctionValueNames::of(program),
        }
    }

    pub fn block(
        &self,
        lender: &Lender,
        lent: &LentParameter,
        parameters: &LentParameters<'_>,
    ) -> bool {
        let passing = PassingParameters::up_to(parameters, lender.parameter);
        self.returned.hold_any_of(&passing)
            || self.reach_a_function_value(&passing, lent, parameters)
    }

    fn reach_a_function_value(
        &self,
        passing: &FxHashSet<BindingId>,
        lent: &LentParameter,
        parameters: &LentParameters<'_>,
    ) -> bool {
        (passing.iter().chain(&lent.taking_functions))
            .filter_map(|parameter| parameters.place(*parameter))
            .any(|place| self.values.include(place.function))
    }
}
