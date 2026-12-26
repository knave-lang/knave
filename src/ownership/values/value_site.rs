use std::rc::Rc;

use super::super::constructor_fields::ConstructorFields;
use crate::core::BindingId;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Clone)]
pub(super) enum ValueSite {
    Argument,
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
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) => {
                (constructors.stored_at(function, position)).map_or(Self::Argument, Self::Field)
            }
            _ => Self::Argument,
        }
    }
}
