use rustc_hash::FxHashMap;

use super::argument_passes::ArgumentPasses;
use super::function_modes::FunctionModes;
use super::parameter_place::ParameterPlace;
use super::taken_mode::TakenMode;
use crate::core::BindingId;
use crate::ownership::named_callee::NamedCallee;
use crate::types::{TypedArgument, TypedExpr, TypedExprKind, TypedProgram};

pub struct LentParameters<'p> {
    modes: FunctionModes<'p>,
    passes: ArgumentPasses<'p>,
    places: FxHashMap<BindingId, ParameterPlace>,
}

impl<'p> LentParameters<'p> {
    pub fn new(program: &'p TypedProgram, modes: FunctionModes<'p>) -> Self {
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

    pub fn calls_of(&self, function: BindingId) -> &[&'p [TypedArgument]] {
        self.passes.calls_of(function)
    }

    pub fn reaches_an_inferred_parameter(&self, parameter: ParameterPlace) -> bool {
        let Some(local) = self.parameter_at(parameter) else {
            return false;
        };
        (self.passes.takers_of(local))
            .filter(|taker| taker.function != parameter.function)
            .any(|taker| self.modes.is_inferred(taker))
    }

    pub fn mode_taken_by(&self, function: &TypedExpr, position: usize) -> Option<TakenMode> {
        if let TypedExprKind::Fn(lambda) = &function.kind {
            return (self.modes.closure_mode(lambda, position)).map(TakenMode::AsLent);
        }
        let function = NamedCallee::of(function)?;
        self.modes.mode_at(ParameterPlace { function, position })
    }
}
