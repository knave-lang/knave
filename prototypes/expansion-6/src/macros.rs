mod macro_table;
mod warnings_facet;

pub use macro_table::MacroTable;
pub use warnings_facet::WarningsFacet;

#[derive(Default)]
pub struct MacroRecords {
    pub table: MacroTable,
}
