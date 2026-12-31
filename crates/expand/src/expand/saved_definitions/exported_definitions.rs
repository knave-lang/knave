use std::rc::Rc;

use super::DefinitionValues;
use crate::core::{BindingArena, Expr, ModuleExports};
use crate::expand::Program;

#[derive(Default)]
pub struct ExportedDefinitions {
    exports: ModuleExports,
    values: DefinitionValues,
}

impl ExportedDefinitions {
    pub fn of(program: &Program, path: &str) -> Option<Self> {
        let mut modules = program.modules.iter();
        let module = modules.find(|module| module.path.as_str() == path)?;
        Some(Self {
            exports: module.exports().clone(),
            values: DefinitionValues::of(&program.pending_definitions, [module]),
        })
    }

    pub fn value_named(&self, name: &str, bindings: &BindingArena) -> Option<Rc<Expr>> {
        let exported = self.exports.binding_named(name, bindings)?;
        self.values.value_of(exported)
    }
}
