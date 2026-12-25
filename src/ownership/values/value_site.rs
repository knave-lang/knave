use std::rc::Rc;

use super::super::constructor_fields::ConstructorFields;
use super::super::function_value::FunctionValue;
use crate::core::BindingId;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Clone)]
pub(super) enum ValueSite {
    Argument,
    Stored,
    Field(Rc<str>),
    Local(BindingId),
}

impl ValueSite {
    pub(super) fn of_argument(
        constructors: &ConstructorFields,
        callee: &TypedExpr,
        position: usize,
    ) -> Self {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function)) => {
                (constructors.stored_at(function, position)).map_or(Self::Argument, Self::Field)
            }
            _ => Self::Argument,
        }
    }

    pub(super) fn compared(
        &self,
        function: FunctionValue,
        expected: &Type,
    ) -> (FunctionValue, Type) {
        match self {
            Self::Stored => (
                function.without_written_lifetimes(),
                expected.without_written_lifetimes(),
            ),
            Self::Argument | Self::Field(_) | Self::Local(_) => (function, expected.clone()),
        }
    }
}
