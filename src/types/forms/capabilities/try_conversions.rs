use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::try_source::TrySource;
use crate::types::ty::Type;

pub(in crate::types) trait TryConversions {
    fn try_source(&self, operand: &Type) -> Option<TrySource>;

    fn convert_try_error(
        &mut self,
        source: &TrySource,
        returns: &Type,
        span: Span,
    ) -> Result<(), Diagnostic>;
}
