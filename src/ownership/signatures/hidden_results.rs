use super::{
    EmittedParameters, ImplementedMethods, MethodSignature, ResultClosures, SharedLifetimes,
};
use crate::types::{HiddenValues, Pipelines, Type, TypePosition, TypedDefinition, TypedProgram};

#[derive(Clone, Copy)]
pub struct HiddenResults<'a> {
    program: &'a TypedProgram,
    pipelines: Pipelines<'a>,
}

impl<'a> HiddenResults<'a> {
    pub fn new(program: &'a TypedProgram) -> Self {
        Self {
            program,
            pipelines: Pipelines::new(program.declarations.types().rust_types()),
        }
    }

    pub fn hidden_by(&self, definition: &TypedDefinition) -> Option<HiddenValues> {
        let Type::Function(_, _, result) = &definition.value.ty else {
            return None;
        };
        self.hidden_in(result, definition)
    }

    pub fn closures_from(&self, definition: &TypedDefinition) -> ResultClosures {
        if !definition.is_written_in_knave(self.program.declarations.traits()) {
            return ResultClosures::FromArguments;
        }
        match self.hidden_by(definition) {
            Some(hidden) => ResultClosures::Hidden(hidden),
            None if self.may_hide_once_instantiated(definition) => {
                ResultClosures::HiddenOnceInstantiated
            }
            None => ResultClosures::Pointers,
        }
    }

    fn may_hide_once_instantiated(&self, definition: &TypedDefinition) -> bool {
        let Type::Function(_, _, result) = &definition.value.ty else {
            return false;
        };
        let instantiations = &self.program.ownership.single_instantiations;
        let instantiated = instantiations.pinned(result);
        instantiations.leaves_undecided(&instantiated)
            || (instantiated != **result && self.hidden_in(&instantiated, definition).is_some())
    }

    fn hidden_in(&self, result: &Type, definition: &TypedDefinition) -> Option<HiddenValues> {
        if !self.pipelines.may_hold_a_closure(result) {
            return None;
        }
        let parameters = EmittedParameters::new(self.program).of(definition)?;
        self.pipelines
            .hidden_in(result, self.position(definition, &parameters))
    }

    fn position(&self, definition: &TypedDefinition, parameters: &[Type]) -> TypePosition {
        let traits = self.program.declarations.traits();
        match definition.value.lambda_value() {
            _ if definition.is_trait_method(traits) => {
                self.position_of_method(definition, parameters)
            }
            Some(lambda) => SharedLifetimes::new(self.program)
                .result_tie_of_function_taking(parameters, definition, lambda)
                .position(),
            None => TypePosition::StaticResult,
        }
    }

    fn position_of_method(
        &self,
        definition: &TypedDefinition,
        parameters: &[Type],
    ) -> TypePosition {
        let method = MethodSignature {
            definition,
            ty: &definition.value.ty,
            receiver: ImplementedMethods::new(self.program).receiver(definition.binding),
        };
        let lifetimes = (self.program.ownership.method_lifetimes).of(definition.binding);
        SharedLifetimes::new(self.program)
            .result_tie_of_method_taking(parameters, &method, &lifetimes)
            .position()
    }
}
