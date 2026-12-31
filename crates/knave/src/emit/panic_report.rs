mod form_piece;
mod form_scan;
mod indented_source;
mod panic_hook;
mod panic_kinds;
mod panic_locations;
mod panic_range;
mod panic_span_encoding;
mod panic_span_table;
mod quoted_text;
mod rust_positions;
mod type_argument_list;

use self::panic_hook::PanicHook;
use self::panic_span_table::PanicSpanTable;
use super::writer::SpanMap;
use crate::source::SourceMap;

pub(super) struct PanicReport {
    span_table: String,
}

impl PanicReport {
    pub(super) fn of(code: &str, span_map: &SpanMap, sources: &SourceMap) -> Self {
        Self {
            span_table: PanicSpanTable::new(code, sources).line_of(span_map),
        }
    }

    pub(super) fn write_at_the_end_of(&self, code: &mut String) {
        PanicHook::write_at_the_end_of_the_runtime(code);
        code.push_str(&self.span_table);
    }
}
