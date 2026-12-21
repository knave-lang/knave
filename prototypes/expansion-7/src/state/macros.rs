mod macro_table;

pub use macro_table::MacroTable;

#[derive(Default)]
pub struct MacroRecords {
    pub table: MacroTable,
}
