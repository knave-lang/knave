use super::parameterized::Parameterized;
use crate::core::BindingId;
use crate::types::typed::TypedLambda;

impl Parameterized for TypedLambda {
    fn parameter_bindings(&self) -> impl Iterator<Item = BindingId> + Clone + '_ {
        self.params.iter().map(|param| param.binding)
    }
}
