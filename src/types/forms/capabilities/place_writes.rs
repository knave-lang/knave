use crate::diagnostic::Diagnostic;
use crate::types::fields::AccessPath;
use crate::types::forms::SyntheticCall;
use crate::types::typed::TypedExpr;

pub(in crate::types) trait PlaceWrites {
    fn type_place_write(
        &mut self,
        call: SyntheticCall<'_>,
        path: AccessPath<usize>,
    ) -> Result<TypedExpr, Diagnostic>;
}
