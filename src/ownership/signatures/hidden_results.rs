use super::{
    MethodElisions, MethodSignature, ResultClosures, ResultPositions, TraitMethodElisions,
};
use crate::types::{
    DefinitionTable, HiddenValues, Pipelines, Type, TypePosition, TypedDefinition, TypedProgram,
};

#[derive(Clone, Copy)]
pub struct HiddenResults<'a> {
    program: &'a TypedProgram,
    definitions: &'a DefinitionTable<'a>,
    pipelines: Pipelines<'a>,
}

impl<'a> HiddenResults<'a> {
    pub fn new(program: &'a TypedProgram, definitions: &'a DefinitionTable<'a>) -> Self {
        Self {
            program,
            definitions,
            pipelines: Pipelines::new(program.declarations.types().rust_types()),
        }
    }

    pub fn hidden_by(&self, definition: &TypedDefinition) -> Option<HiddenValues> {
        let Type::Function(_, parameters, result) = &definition.value.ty else {
            return None;
        };
        if !self.pipelines.may_hold_a_closure(result) {
            return None;
        }
        self.pipelines
            .hidden_in(result, self.position(definition, parameters))
    }

    pub fn closures_from(&self, definition: &TypedDefinition) -> ResultClosures {
        let is_written_in_knave =
            definition.value.lambda_value().is_some() || self.is_trait_method(definition);
        if !is_written_in_knave {
            return ResultClosures::FromArguments;
        }
        match self.hidden_by(definition) {
            Some(hidden) => ResultClosures::Hidden(hidden),
            None => ResultClosures::Pointers,
        }
    }

    fn position(&self, definition: &TypedDefinition, parameters: &[Type]) -> TypePosition {
        let instantiations = &self.program.ownership.single_instantiations;
        let emitted: Vec<Type> = (parameters.iter())
            .map(|parameter| instantiations.pinned(parameter))
            .collect();
        match definition.value.lambda_value() {
            _ if self.is_trait_method(definition) => self.position_of_method(definition, &emitted),
            Some(lambda) => {
                ResultPositions::new(self.program).of_function(definition, lambda, &emitted)
            }
            None => TypePosition::StaticResult,
        }
    }

    fn position_of_method(
        &self,
        definition: &TypedDefinition,
        parameters: &[Type],
    ) -> TypePosition {
        let elisions = TraitMethodElisions::new(self.program);
        let methods = MethodElisions::new(self.program, self.definitions, &elisions);
        let method = MethodSignature {
            definition,
            ty: &definition.value.ty,
            receiver: methods.receiver(definition.binding),
        };
        let lifetimes = methods.lifetimes(definition.binding);
        ResultPositions::new(self.program).of_method(&method, &lifetimes, parameters)
    }

    fn is_trait_method(&self, definition: &TypedDefinition) -> bool {
        let methods = self.program.declarations.traits().methods();
        methods.get(&definition.binding).is_some()
    }
}
