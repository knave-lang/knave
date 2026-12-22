use super::rust_types::RustTypeTable;
use super::ty::Type;
use super::typed::{TypedBinder, TypedDefinition, TypedLambda};
use super::unifier::Unifier;
use crate::core::BindingId;

pub(super) struct VectorParameters<'a> {
    rust_types: &'a RustTypeTable,
    unifier: &'a Unifier,
}

impl<'a> VectorParameters<'a> {
    pub(super) fn new(rust_types: &'a RustTypeTable, unifier: &'a Unifier) -> Self {
        Self {
            rust_types,
            unifier,
        }
    }

    fn has_inferred_mode(&self, parameter: &TypedBinder) -> bool {
        let ty = self.unifier.resolve(&parameter.ty);
        !parameter.annotated
            && matches!(ty, Type::Named(binding, _) if self.rust_types.is_vector(binding))
    }

    pub(super) fn function_inferring_a_mode<'d>(
        &self,
        definition: &'d TypedDefinition,
    ) -> Option<(BindingId, &'d TypedLambda)> {
        let lambda = definition.value.lambda_value()?;
        let mut parameters = lambda.params.iter();
        parameters
            .any(|parameter| self.has_inferred_mode(parameter))
            .then_some((definition.binding, lambda))
    }
}
