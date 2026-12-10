use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::checker::TypeChecker;
use crate::types::forms::{RecursiveTryWarnings, TryConversions, TrySources, TryTargets};
use crate::types::try_source::TrySource;
use crate::types::try_target::TryTarget;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

impl TryTargets for TypeChecker {
    fn try_target(&self) -> TryTarget {
        self.scope
            .frame()
            .expect("expansion checks that `try` is inside a function")
            .try_target()
            .clone()
    }
}

impl TrySources for TypeChecker {
    fn try_source(&self, operand: &Type) -> Option<TrySource> {
        TrySource::of(operand, self.declarations.types())
    }
}

impl TryConversions for TypeChecker {
    fn convert_try_error(
        &mut self,
        source: &TrySource,
        returns: &Type,
        span: Span,
    ) -> Result<(), Diagnostic> {
        self.try_conversion().convert(source, returns, span)
    }
}

impl RecursiveTryWarnings for TypeChecker {
    fn report_unknown_recursive_try(
        &mut self,
        value: &TypedExpr,
        span: Span,
    ) -> Option<Result<(), Diagnostic>> {
        self.recursive_try_warning_report(value, span)
    }
}
