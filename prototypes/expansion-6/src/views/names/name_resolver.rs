use crate::state::bindings::{Binding, BindingTable};

pub struct NameResolver<'a> {
    table: &'a BindingTable,
}

impl<'a> NameResolver<'a> {
    pub fn new(table: &'a BindingTable) -> Self {
        Self { table }
    }

    pub fn resolve(&self, name: &str) -> Option<Binding> {
        self.table.resolve(name).cloned()
    }
}
