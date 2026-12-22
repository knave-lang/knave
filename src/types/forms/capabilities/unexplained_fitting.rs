use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::expectation::Expectation;
use crate::types::ty::Type;

pub(in crate::types) trait UnexplainedFitting {
    fn fit_unexplained(
        &mut self,
        expectation: Expectation,
        found: &Type,
        span: Span,
    ) -> Result<(), Diagnostic>;
}
