use crate::core::Expr;
use crate::diagnostic::Diagnostic;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

pub(in crate::types) trait CopiedOptions {
    fn returns_parameter(&self, argument: &Expr) -> bool;

    fn default_beside_lent_copy(
        &self,
        parameters: &[Type],
        position: usize,
        option: &TypedExpr,
    ) -> Option<usize>;

    fn copy_out_beside(
        &mut self,
        default: &TypedExpr,
        option: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic>;
}
