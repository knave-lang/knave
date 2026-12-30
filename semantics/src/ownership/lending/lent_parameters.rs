use rustc_hash::FxHashMap;

use super::argument_passes::ArgumentPasses;
use super::function_modes::FunctionModes;
use super::parameter_place::ParameterPlace;
use crate::core::BindingId;
use crate::types::TypedProgram;

pub struct LentParameters<'p> {
    modes: FunctionModes<'p>,
    passes: ArgumentPasses,
    places: FxHashMap<BindingId, ParameterPlace>,
}

impl<'p> LentParameters<'p> {
    pub fn new(program: &TypedProgram, modes: FunctionModes<'p>) -> Self {
        Self {
            passes: ArgumentPasses::of(program),
            places: modes.places().collect(),
            modes,
        }
    }

    pub fn place(&self, parameter: BindingId) -> Option<ParameterPlace> {
        self.places.get(&parameter).copied()
    }

    pub fn parameter_at(&self, place: ParameterPlace) -> Option<BindingId> {
        self.modes.parameter_at(place)
    }

    pub fn owning_takers(&self, parameter: BindingId) -> Option<Vec<ParameterPlace>> {
        let function = self.place(parameter)?.function;
        (self.modes.owning_uses(parameter, function).into_iter())
            .map(|read| self.passes.taker_of(parameter, read))
            .collect()
    }

    pub fn is_called(&self, function: BindingId) -> bool {
        self.passes.call(function)
    }
}
