use std::collections::BTreeMap;

use crate::syntax::Form;

#[derive(Default)]
pub struct SourceMap {
    modules: BTreeMap<String, Vec<Form>>,
}

impl SourceMap {
    pub fn add(&mut self, module: &str, forms: Vec<Form>) {
        self.modules.insert(module.to_string(), forms);
    }

    pub fn forms(&self, module: &str) -> Option<Vec<Form>> {
        self.modules.get(module).cloned()
    }
}
