use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Binding {
    Global(String),
    Macro(String),
}

#[derive(Default)]
pub struct BindingTable {
    bindings: BTreeMap<String, Binding>,
}

impl BindingTable {
    pub fn define(&mut self, name: &str, binding: Binding) {
        self.bindings.insert(name.to_string(), binding);
    }

    pub fn resolve(&self, name: &str) -> Option<&Binding> {
        self.bindings.get(name)
    }
}
