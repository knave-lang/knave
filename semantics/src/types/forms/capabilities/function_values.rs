use crate::diagnostic::Diagnostic;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

pub(in crate::types) trait FunctionValues {
    fn contains_box_object(&mut self, ty: &Type) -> bool;
    fn wrap_function_value(
        &mut self,
        parameter: &Type,
        value: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic>;
}
