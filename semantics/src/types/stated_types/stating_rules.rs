use super::local_source::LocalSource;
use crate::core::BindingId;
use crate::types::ty::Type;
use crate::types::typed::{TypedBinder, TypedDefinition, TypedExpr, TypedLambda, TypedProgram};

pub trait StatingRules {
    fn program(&self) -> &TypedProgram;

    fn definition(&self, binding: BindingId) -> Option<&TypedDefinition>;

    fn number_literals_state_their_type(&self) -> bool;

    fn let_states_its_type(&self, binder: &TypedBinder, value: &TypedExpr) -> bool;

    fn stated_parameter_types<'l>(&self, closure: &'l TypedLambda) -> Vec<Option<&'l Type>>;

    fn untyped_source(&self, local: BindingId) -> Option<LocalSource<'_>>;
}
