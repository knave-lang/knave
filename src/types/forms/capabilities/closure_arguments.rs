use crate::core::Lambda;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::function_shape::FunctionShape;
use crate::types::typed::TypedExpr;

pub(in crate::types) trait ClosureArguments {
    fn type_closure_argument(
        &mut self,
        lambda: &Lambda,
        span: Span,
        parameter: &FunctionShape,
    ) -> Result<TypedExpr, Diagnostic>;
}
