use crate::diagnostic::Diagnostic;
use crate::types::collections::ArgumentSite;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

pub(in crate::types) trait IteratedArguments {
    fn iterate_argument(
        &mut self,
        parameter: &Type,
        site: &ArgumentSite<'_>,
        value: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic>;
}
