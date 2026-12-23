use super::judged_definitions::JudgedDefinitions;
use super::typed::{TypedDefinition, TypedModule, TypedProgram};
use crate::core::BindingId;
use crate::modules::ModuleSources;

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

    pub fn judged(&self) -> impl Iterator<Item = &'p TypedDefinition> + use<'p> {
        self.judged_in(&self.program.modules)
    }

    pub fn judged_of_user(&self) -> impl Iterator<Item = &'p TypedDefinition> + use<'p> {
        let user_modules =
            (self.program.modules.iter()).filter(|module| !ModuleSources::is_prelude(&module.path));
        self.judged_in(user_modules)
    }

    pub fn replaced(&self) -> impl Iterator<Item = &'p TypedDefinition> + use<'p> {
        let copies = &self.program.ownership.field_copies;
        (self.iter()).filter(|definition| copies.replaces(definition.binding))
    }

    pub fn find(&self, binding: BindingId) -> Option<&'p TypedDefinition> {
        self.iter().find(|definition| definition.binding == binding)
    }

    fn judged_in<M: IntoIterator<Item = &'p TypedModule>>(
        &self,
        modules: M,
    ) -> impl Iterator<Item = &'p TypedDefinition> + use<'p, M> {
        JudgedDefinitions::new(&self.program.ownership.field_copies).of(modules)
    }
}
