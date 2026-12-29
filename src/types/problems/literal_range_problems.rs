use crate::core::PrimitiveType;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::reader::Number;
use crate::source::Span;

pub struct LiteralRangeProblems<'n> {
    number: &'n Number,
    span: Span,
}

impl<'n> LiteralRangeProblems<'n> {
    pub(in crate::types) fn new(number: &'n Number, span: Span) -> Self {
        Self { number, span }
    }

    pub(in crate::types) fn out_of_range(&self, misfit: PrimitiveType) -> Diagnostic {
        let (literal, type_name) = (self.number.text(), misfit.names().shown());
        Diagnostic::error(
            DiagnosticCode::LITERAL_OUT_OF_RANGE,
            format!("the literal `{literal}` does not fit in `{type_name}`"),
            Label::new(self.span, format!("out of range for `{type_name}`")),
        )
    }
}
