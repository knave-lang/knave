mod binding_table;

pub use binding_table::{Binding, BindingTable};

#[derive(Default)]
pub struct ProgramBindings {
    pub table: BindingTable,
}
