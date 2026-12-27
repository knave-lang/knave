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
        only_read && (self.pinned(parameter)).is_some_and(|pinned| self.copy.is_small_copy(pinned))
    }

    pub fn include_without_a_borrow(&self, parameter: &TypedBinder) -> bool {
        self.include(parameter)
            && (self.pinned(parameter)).is_some_and(|pinned| !pinned.is_reference())
    }

    fn pinned(&self, parameter: &TypedBinder) -> Option<&'p Type> {
        let Type::Generic(generic) = parameter.ty.referent() else {
            return None;
        };
        (self.program.ownership.single_instantiations).type_of(*generic)
    }
}
