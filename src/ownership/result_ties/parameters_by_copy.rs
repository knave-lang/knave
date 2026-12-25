use crate::types::{CopyRules, ParamMode, Type, TypedBinder, TypedProgram};

pub struct ParametersByCopy<'p> {
    program: &'p TypedProgram,
    copy: CopyRules<'p>,
}

impl<'p> ParametersByCopy<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            copy: CopyRules::new(&program.declarations, &program.generics),
        }
    }

    pub fn include(&self, parameter: &TypedBinder) -> bool {
        let modes = &self.program.ownership.parameter_modes;
        let only_read = matches!(
            modes.mode(parameter.binding),
            Some(ParamMode::Copy | ParamMode::Ref)
        );
        only_read && !parameter.annotated && self.pin_to_copy(&parameter.ty)
    }

    fn pin_to_copy(&self, parameter: &Type) -> bool {
        let Type::Generic(generic) = parameter.referent() else {
            return false;
        };
        let instantiations = &self.program.ownership.single_instantiations;
        instantiations
            .type_of(*generic)
            .is_some_and(|pinned| !pinned.is_reference() && self.copy.is_small_copy(pinned))
    }
}
