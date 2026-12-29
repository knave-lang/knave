use super::parameter_place::ParameterPlace;
use super::taken_mode::TakenMode;
use crate::core::BindingId;
use crate::ownership::functions::{FunctionTable, ParamMode};
use crate::ownership::inferred_modes::InferredModes;
use crate::ownership::modes::ModeInference;
use crate::source::Span;
use crate::types::{TailCalls, TypedLambda};

pub struct FunctionModes<'p> {
    functions: &'p FunctionTable,
    inferred: &'p InferredModes,
    inference: ModeInference<'p>,
}

impl<'p> FunctionModes<'p> {
    pub fn new(
        functions: &'p FunctionTable,
        inferred: &'p InferredModes,
        inference: ModeInference<'p>,
    ) -> Self {
        Self {
            functions,
            inferred,
            inference,
        }
    }

    pub fn places(&self) -> impl Iterator<Item = (BindingId, ParameterPlace)> + '_ {
        (self.functions.definition_bindings()).flat_map(|function| {
            let info = self.functions.definition(function);
            (info.into_iter().flat_map(|info| &info.params).enumerate())
                .map(move |(position, slot)| (slot.binding, ParameterPlace { function, position }))
        })
    }

    pub fn parameter_at(&self, place: ParameterPlace) -> Option<BindingId> {
        let function = self.functions.definition(place.function)?;
        Some(function.params.get(place.position)?.binding)
    }

    pub fn is_inferred(&self, place: ParameterPlace) -> bool {
        (self.functions.definition(place.function))
            .and_then(|function| function.params.get(place.position))
            .is_some_and(|slot| slot.inferable)
    }

    pub fn mode_at(&self, place: ParameterPlace) -> Option<TakenMode> {
        match self.parameter_at(place) {
            Some(parameter) => {
                (self.inferred.modes().get(&parameter).copied()).map(TakenMode::AsLent)
            }
            None => self.local_closure_mode(place),
        }
    }

    pub fn closure_mode(&self, lambda: &TypedLambda, position: usize) -> Option<ParamMode> {
        let parameter = lambda.params.get(position)?;
        if parameter.has_annotation && ParamMode::of_reference(&parameter.ty).is_none() {
            return Some(ParamMode::Own);
        }
        Some((self.inference).closure_parameter_mode(lambda, parameter, self.inferred.modes()))
    }

    fn local_closure_mode(&self, place: ParameterPlace) -> Option<TakenMode> {
        let closure = &self.functions.get(place.function)?.lambda;
        let mode = self.closure_mode(closure, place.position)?;
        let parameter = closure.params.get(place.position)?;
        Some(match ParamMode::of_reference(&parameter.ty) {
            Some(_) => TakenMode::AsLent(mode),
            None => TakenMode::TypedByValue(mode),
        })
    }

    pub fn owning_uses(&self, parameter: BindingId, function: BindingId) -> Vec<Span> {
        if self.is_rebuilt(parameter, function) {
            return Vec::new();
        }
        self.inference
            .owning_uses(function, self.inferred.modes())
            .into_iter()
            .filter(|(owned, _)| *owned == parameter)
            .map(|(_, read)| read)
            .collect()
    }

    fn is_rebuilt(&self, parameter: BindingId, function: BindingId) -> bool {
        (self.functions.definition(function)).is_some_and(|info| {
            TailCalls::of(Some(function), &info.lambda)
                .rebuilt_parameters(&info.lambda)
                .contains(&parameter)
        })
    }
}
