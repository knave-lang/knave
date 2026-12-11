use crate::core::Expr;
use crate::diagnostic::Diagnostic;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

pub(in crate::types) trait GuidedChildTyping {
    fn type_child_guided_by(
        &mut self,
        child: &Expr,
        expected: &Type,
    ) -> Result<TypedExpr, Diagnostic>;
}
