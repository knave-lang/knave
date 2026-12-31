use super::local_source::LocalSource;
use crate::core::BindingId;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::{TypedBinder, TypedDefinition, TypedExpr, TypedLambda, TypedProgram};

pub trait StatingRules {
    fn program(&self) -> &TypedProgram;

    fn definition(&self, binding: BindingId) -> Option<&TypedDefinition>;

    fn number_literal_states_its_type(&self, literal: &TypedExpr) -> bool;

    fn literal_that_replaces<'e>(&self, block: &'e TypedExpr) -> Option<&'e TypedExpr>;

    fn writes_type_argument(&self, function: &TypedExpr, parameter: GenericId) -> bool;

    fn let_states_its_type(&self, binder: &TypedBinder, value: &TypedExpr) -> bool;

    fn closures_state_their_types(&self) -> bool {
        true
    }

    fn stated_parameter_types<'l>(&self, closure: &'l TypedLambda) -> Vec<Option<&'l Type>>;

    fn called_parameter_types<'l>(
        &self,
        _: &TypedExpr,
        closure: &'l TypedLambda,
    ) -> Vec<Option<&'l Type>> {
        self.stated_parameter_types(closure)
    }

    fn untyped_source(&self, local: BindingId) -> Option<LocalSource<'_>>;
}
