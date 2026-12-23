use crate::core::Expr;
use crate::diagnostic::Diagnostic;
use crate::types::ty::Type;

pub(in crate::types) trait MismatchReports {
    fn continue_after(&mut self, diagnostic: Diagnostic) -> Result<(), Diagnostic>;
    fn result_after(&mut self, arguments: &[Expr], result: Type) -> Type;
}
