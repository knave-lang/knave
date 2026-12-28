use crate::types::{
    CopyRules, ExtraLayers, ParamMode, Type, TypedArgument, TypedBinder, TypedProgram,
};

pub(super) struct EmittedParameters<'p> {
    program: &'p TypedProgram,
    copy: CopyRules<'p>,
}

impl<'p> EmittedParameters<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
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
        let emitted = (instantiations.settle_references_of(&parameter.ty))
            .then(|| self.emitted_type(parameter));
        ExtraLayers::of(argument, emitted.as_ref())
            .passing(&passed)
            .count_after_the_pin()
    }

    fn emitted_type(&self, parameter: &TypedBinder) -> Type {
        let instantiations = &self.program.ownership.single_instantiations;
        let instantiated = instantiations.instantiated(&parameter.ty);
        (self.type_after_the_pin(parameter, &instantiated))
            .cloned()
            .unwrap_or(instantiated)
    }

    fn type_after_the_pin<'t>(
        &self,
        parameter: &TypedBinder,
        instantiated: &'t Type,
    ) -> Option<&'t Type> {
        if !self.is_lent_by_its_mode(parameter) {
            return None;
        }
        let pinned = instantiated.referent();
        let Type::Ref(_, referent) = pinned else {
            return None;
        };
        if self.copy.is_small_copy(referent) && !referent.is_held_as_view() {
            Some(referent)
        } else {
            Some(pinned)
        }
    }

    fn is_lent_by_its_mode(&self, parameter: &TypedBinder) -> bool {
        let modes = &self.program.ownership.parameter_modes;
        !parameter.annotated && modes.mode(parameter.binding) == Some(ParamMode::Ref)
    }
}
