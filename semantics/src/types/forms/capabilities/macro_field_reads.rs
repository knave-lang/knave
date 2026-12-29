use crate::core::FieldLabel;
use crate::source::Span;

pub(in crate::types) trait MacroFieldReads {
    fn record_macro_field_read(&mut self, label: &FieldLabel, span: Span);
}
