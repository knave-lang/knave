use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::rewritten_functions::RewrittenFunctions;
use crate::core::BindingId;
use crate::modules::ModuleSources;
use crate::types::{TypedDefinition, TypedModule, TypedProgram};

pub struct TextDefinitions<'p> {
    modules: &'p [TypedModule],
    definitions: FxHashMap<BindingId, &'p TypedDefinition>,
    functions: Rc<RewrittenFunctions>,
}

impl<'p> TextDefinitions<'p> {
    pub fn of(program: &'p TypedProgram, functions: Rc<RewrittenFunctions>) -> Self {
        let definitions = (program.modules.iter())
            .flat_map(|module| &module.definitions)
            .map(|definition| (definition.binding, definition))
            .collect();
        Self {
            modules: &program.modules,
            definitions,
            functions,
        }
    }

    pub fn get(&self, binding: BindingId) -> Option<&'p TypedDefinition> {
        self.definitions.get(&binding).copied()
    }

    pub fn written_modules(&self) -> impl Iterator<Item = &'p TypedModule> + '_ {
        (self.modules.iter()).filter(|module| !ModuleSources::is_prelude(&module.path))
    }

    pub fn rewritten(&self) -> impl Iterator<Item = &'p TypedDefinition> + '_ {
        (self.modules.iter()).flat_map(|module| self.rewritten_in(module))
    }

    pub fn rewritten_by_user(&self) -> impl Iterator<Item = &'p TypedDefinition> + '_ {
        (self.written_modules()).flat_map(|module| self.rewritten_in(module))
    }

    pub fn rewritten_in<'m>(
        &self,
        module: &'m TypedModule,
    ) -> impl Iterator<Item = &'m TypedDefinition> + use<'m, '_, 'p> {
        (module.definitions.iter()).filter(|definition| self.functions.include(definition))
    }
}
