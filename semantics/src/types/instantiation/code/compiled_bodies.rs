use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::{CodeWalk, CompiledCode, RunParameters};
use crate::core::BindingId;
use crate::types::instantiation::Implementations;
use crate::types::typed::{TypedDefinition, TypedProgram};

pub(in crate::types::instantiation) struct CompiledBodies<'p> {
    program: &'p TypedProgram,
    implementations: &'p Implementations<'p>,
    known: FxHashMap<BindingId, Rc<CompiledCode>>,
}

impl<'p> CompiledBodies<'p> {
    pub(in crate::types::instantiation) fn new(
        program: &'p TypedProgram,
        implementations: &'p Implementations<'p>,
    ) -> Self {
        Self {
            program,
            implementations,
            known: FxHashMap::default(),
        }
    }

    pub(in crate::types::instantiation) fn of(
        &mut self,
        definition: &'p TypedDefinition,
    ) -> Rc<CompiledCode> {
        if let Some(known) = self.known.get(&definition.binding) {
            return Rc::clone(known);
        }
        self.known.insert(definition.binding, Rc::default());
        let (program, implementations) = (self.program, self.implementations);
        let code = CodeWalk::new(program, implementations, self).of(&definition.value);
        let code = Rc::new(code);
        self.known.insert(definition.binding, Rc::clone(&code));
        code
    }
}

impl<'p> RunParameters<'p> for CompiledBodies<'p> {
    fn surely_runs(&mut self, function: &'p TypedDefinition, position: usize) -> bool {
        let Some(lambda) = function.value.lambda_value() else {
            return false;
        };
        let parameter = lambda.params[position].binding;
        self.of(function).surely_runs(parameter)
    }
}
