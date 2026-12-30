use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::modules::ModuleSources;
use crate::types::{TypedDefinition, TypedModule, TypedProgram};

pub struct TextDefinitions<'p> {
    modules: &'p [TypedModule],
    definitions: FxHashMap<BindingId, &'p TypedDefinition>,
}

impl<'p> TextDefinitions<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        let definitions = (program.modules.iter())
            .flat_map(|module| &module.definitions)
            .map(|definition| (definition.binding, definition))
            .collect();
        Self {
            modules: &program.modules,
            definitions,
        }
    }

    pub fn get(&self, binding: BindingId) -> Option<&'p TypedDefinition> {
        self.definitions.get(&binding).copied()
    }

    pub fn written_modules(&self) -> impl Iterator<Item = &'p TypedModule> + '_ {
        (self.modules.iter()).filter(|module| !ModuleSources::is_prelude(&module.path))
    }
}
