use crate::core::BindingId;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;
use crate::types::wrapper::PreparedFunctionValue;

pub(in crate::types) trait FunctionValueWrappers {
    fn prepare_wrapper(
        &mut self,
        expected_parameters: &[Type],
        value: TypedExpr,
        function: BindingId,
    ) -> PreparedFunctionValue;
}
