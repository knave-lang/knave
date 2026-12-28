use crate::core::{BindingArena, BindingId, BindingKind};
use crate::types::display::NameDisplay;
use crate::types::forms::{Bindings, FunctionValueWrappers};
use crate::types::named_functions::{FunctionValueWrapper, PreparedFunctionValue};
use crate::types::problems::OwnerName;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

pub(in crate::types) trait BindingAccess {
    fn bindings(&self) -> &BindingArena;
    fn bindings_mut(&mut self) -> &mut BindingArena;
}

impl<C: BindingAccess> Bindings for C {
    fn binding_name(&self, binding: BindingId) -> String {
        self.bindings().get(binding).name().to_string()
    }

    fn shown_name(&self, binding: BindingId) -> String {
        NameDisplay::new(self.bindings()).show(binding)
    }

    fn owner_name(&self, binding: BindingId) -> OwnerName {
        OwnerName::of(self.bindings(), binding)
    }

    fn binding_kind(&self, binding: BindingId) -> BindingKind {
        self.bindings().get(binding).kind()
    }
}

impl<C: BindingAccess> FunctionValueWrappers for C {
    fn prepare_wrapper(
        &mut self,
        expected_parameters: &[Type],
        value: TypedExpr,
        function: BindingId,
    ) -> PreparedFunctionValue {
        FunctionValueWrapper::new(self.bindings_mut()).prepare(expected_parameters, value, function)
    }
}
