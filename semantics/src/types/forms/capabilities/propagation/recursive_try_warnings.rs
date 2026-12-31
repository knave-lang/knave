use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::typed::TypedExpr;

pub(in crate::types) trait RecursiveTryWarnings {
    fn report_unknown_recursive_try(
        &mut self,
        value: &TypedExpr,
        span: Span,
    ) -> Option<Result<(), Diagnostic>>;
}
