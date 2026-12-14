use std::collections::BTreeSet;

use crate::syntax::Expr;

#[derive(Default)]
pub struct ModuleRegistry {
    loaded: BTreeSet<String>,
    definitions: Vec<(String, Expr)>,
}

impl ModuleRegistry {
    pub fn starts_loading(&mut self, module: &str) -> bool {
        self.loaded.insert(module.to_string())
    }

    pub fn record(&mut self, definitions: Vec<(String, Expr)>) {
        self.definitions.extend(definitions);
    }

    pub fn take_definitions(&mut self) -> Vec<(String, Expr)> {
        std::mem::take(&mut self.definitions)
    }
}
