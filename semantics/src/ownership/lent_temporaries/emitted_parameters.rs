use crate::ownership::value_kinds::ValueKind;
use crate::types::{
    CopyRules, ExtraLayers, ParamMode, Type, TypedArgument, TypedBinder, TypedProgram,
};

pub(in crate::ownership) struct EmittedParameters<'p> {
    program: &'p TypedProgram,
    copy: CopyRules<'p>,
}

impl<'p> EmittedParameters<'p> {
    pub(in crate::ownership) fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            copy: CopyRules::new(&program.declarations, &program.generics),
        }
    }

    pub(super) fn references_copied_through(
        &self,
        argument: &TypedArgument,
        parameter: &TypedBinder,
    ) -> usize {
        let instantiations = &self.program.ownership.single_instantiations;
        let passed = instantiations.instantiated(&argument.value.ty);
        let emitted = self.emitted_type(parameter);
        ExtraLayers::of(argument, emitted.as_ref())
            .passing(&passed)
            .count_after_the_pin()
    }

    pub(in crate::ownership) fn passes_by_copy(&self, parameter: &TypedBinder) -> bool {
        self.is_lent_by_its_mode(parameter)
            && !self.instantiated(parameter).referent().is_reference()
            && (self.emitted_type(parameter)).is_some_and(|emitted| !emitted.is_reference())
    }

    fn emitted_type(&self, parameter: &TypedBinder) -> Option<Type> {
        let instantiations = &self.program.ownership.single_instantiations;
        if !instantiations.settle_references_of(&parameter.ty) {
            return None;
        }
        let instantiated = self.instantiated(parameter);
        Some(if self.is_lent_by_its_mode(parameter) {
            self.lent_as(instantiated.referent())
        } else {
            instantiated
        })
    }

    fn instantiated(&self, parameter: &TypedBinder) -> Type {
        let instantiations = &self.program.ownership.single_instantiations;
        instantiations.instantiated(&parameter.ty)
    }

    fn lent_as(&self, pinned: &Type) -> Type {
        let value = match pinned {
            Type::Ref(_, referent) => referent,
            _ => pinned,
        };
        if ValueKind::of(value, &self.copy).need(ParamMode::Ref) == ParamMode::Copy {
            value.clone()
        } else {
            Type::shared(value.clone())
        }
    }

    fn is_lent_by_its_mode(&self, parameter: &TypedBinder) -> bool {
        let modes = &self.program.ownership.parameter_modes;
        modes.mode(parameter.binding) == Some(ParamMode::Ref)
    }
}
