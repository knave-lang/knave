use super::row_index::RowIndex;
use super::symbol_role::SymbolRole;
use crate::reader::Form;

pub struct TableEntry {
    pub form: Form,
    pub parent: Option<RowIndex>,
    pub depth: usize,
    pub role: SymbolRole,
    pub read_count: usize,
    pub line_count: Option<usize>,
}
