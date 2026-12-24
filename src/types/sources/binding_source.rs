use crate::core::{BindingArena, BindingId, BindingKind};
use crate::types::forms::{Bindings, FunctionValueWrappers};
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;
use crate::types::wrapper::{FunctionValueWrapper, PreparedFunctionValue};

pub(in crate::types) trait BindingSource {
    fn bindings(&self) -> &BindingArena;
    fn bindings_mut(&mut self) -> &mut BindingArena;
}

impl<C: BindingSource> Bindings for C {
    fn binding_name(&self, binding: BindingId) -> String {
        self.bindings().get(binding).name().to_string()
    }

    fn binding_kind(&self, binding: BindingId) -> BindingKind {
        self.bindings().get(binding).kind()
    }
}

impl<C: BindingSource> FunctionValueWrappers for C {
    fn prepare_wrapper(
        &mut self,
        expected_parameters: &[Type],
        value: TypedExpr,
        function: BindingId,
    ) -> PreparedFunctionValue {
        FunctionValueWrapper::new(self.bindings_mut()).prepare(expected_parameters, value, function)
    }
}
