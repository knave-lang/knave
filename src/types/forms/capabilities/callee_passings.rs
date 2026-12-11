use crate::diagnostic::Diagnostic;
use crate::types::borrowed_items::ArgumentSite;
use crate::types::ty::Type;
use crate::types::typed::{Borrow, TypedExpr};

pub(in crate::types) trait CalleePassings {
    fn pass_call_argument(
        &mut self,
        site: &ArgumentSite<'_>,
        parameter: &Type,
        value: &TypedExpr,
    ) -> Result<Borrow, Diagnostic>;
}
