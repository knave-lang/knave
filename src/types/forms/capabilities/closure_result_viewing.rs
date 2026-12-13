use crate::diagnostic::Diagnostic;
use crate::types::ty::Type;
use crate::types::typed::TypedBlock;

pub(in crate::types) trait ClosureResultViewing {
    fn view_closure_result(
        &mut self,
        body: TypedBlock,
        result: &Type,
        found: &Type,
    ) -> Result<TypedBlock, Diagnostic>;
}
