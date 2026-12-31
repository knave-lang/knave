use crate::core::BindingId;
use crate::modules::ModuleSources;
use crate::types::field_copies::JudgedDefinitions;
use crate::types::ty::GenericId;
use crate::types::typed::{TypedDefinition, TypedModule, TypedProgram};

#[derive(Clone, Copy)]
pub struct ProgramDefinitions<'p> {
    program: &'p TypedProgram,
}

impl<'p> ProgramDefinitions<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn iter(&self) -> impl Iterator<Item = &'p TypedDefinition> + use<'p> {
        (self.program.modules.iter()).flat_map(|module| &module.definitions)
    }

    pub fn reached(&self) -> impl Iterator<Item = &'p TypedDefinition> + use<'p> {
        let unreached = &self.program.ownership.reach.unreached;
        (self.iter()).filter(|definition| !unreached.include(definition.binding))
    }

    pub fn judged(&self) -> impl Iterator<Item = &'p TypedDefinition> + use<'p> {
        self.judged_in(&self.program.modules)
    }

    pub fn judged_of_user(&self) -> impl Iterator<Item = &'p TypedDefinition> + use<'p> {
        let user_modules =
            (self.program.modules.iter()).filter(|module| !ModuleSources::is_prelude(&module.path));
        self.judged_in(user_modules)
    }

    pub fn find(&self, binding: BindingId) -> Option<&'p TypedDefinition> {
        self.iter().find(|definition| definition.binding == binding)
    }

    pub(in crate::types) fn generic_over(
        &self,
        generic: GenericId,
    ) -> impl Iterator<Item = &'p TypedDefinition> + use<'p> {
        self.iter().filter(move |definition| {
            let mut params = definition.scheme.params.iter();
            params.any(|param| param.id == generic)
        })
    }

    fn judged_in<M: IntoIterator<Item = &'p TypedModule>>(
        &self,
        modules: M,
    ) -> impl Iterator<Item = &'p TypedDefinition> + use<'p, M> {
        JudgedDefinitions::new(&self.program.ownership.field_copies).of(modules)
    }
}
