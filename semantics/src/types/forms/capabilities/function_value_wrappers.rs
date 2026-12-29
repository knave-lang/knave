use crate::core::BindingId;
use crate::types::named_functions::PreparedFunctionValue;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

pub(in crate::types) trait FunctionValueWrappers {
    fn prepare_wrapper(
        &mut self,
        expected_parameters: &[Type],
        value: TypedExpr,
        function: BindingId,
    ) -> PreparedFunctionValue;
}
