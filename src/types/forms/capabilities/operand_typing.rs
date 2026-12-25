use crate::core::Expr;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::typed::TypedExpr;

pub(in crate::types) trait OperandTyping {
    fn type_operand(&mut self, operand: &Expr, form: Span) -> Result<TypedExpr, Diagnostic>;
}
