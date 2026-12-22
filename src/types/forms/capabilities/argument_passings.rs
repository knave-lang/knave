use crate::diagnostic::Diagnostic;
use crate::types::borrowed_items::ArgumentSite;
use crate::types::ty::Type;
use crate::types::typed::{Borrow, TypedExpr};

pub(in crate::types) trait ArgumentPassings {
    fn is_template_callee(&self, callee: &TypedExpr) -> bool;
    fn passes_as_written(&self, value: &TypedExpr) -> bool;
    fn pass_held_view(
        &mut self,
        callee: Option<&TypedExpr>,
        parameter: &Type,
        value: &TypedExpr,
    ) -> Option<Result<Borrow, Diagnostic>>;
    fn pass_written_receiver(
        &mut self,
        site: &ArgumentSite<'_>,
        parameter: &Type,
        value: &TypedExpr,
    ) -> Option<Result<Borrow, Diagnostic>>;
    fn pass_to_parameter(
        &mut self,
        parameter: &Type,
        value: &TypedExpr,
    ) -> Result<Borrow, Diagnostic>;
}
