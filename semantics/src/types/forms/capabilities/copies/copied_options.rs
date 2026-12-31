use crate::core::Expr;
use crate::diagnostic::Diagnostic;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

pub(in crate::types) trait CopiedOptions {
    fn returned_parameter_positions(&self, arguments: &[Expr]) -> &[usize];

    fn default_beside_lent_copy(
        &self,
        parameters: &[Type],
        position: usize,
        option: &TypedExpr,
    ) -> Option<usize>;

    fn copy_out_if_allowed_beside(
        &mut self,
        default: &TypedExpr,
        option: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic>;
}
