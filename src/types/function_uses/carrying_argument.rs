use super::carried_type::CarriedType;
use super::type_carrier::TypeCarrier;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct CarryingArgument {
    span: Span,
    ty: Type,
    local: Option<BindingId>,
}

impl CarryingArgument {
    pub(super) fn new(value: &TypedExpr) -> Self {
        Self {
            span: value.span,
            ty: value.ty.clone(),
            local: Self::local(value),
        }
    }

    pub(super) fn carried(self) -> CarriedType {
        CarriedType {
            carrier: TypeCarrier::Argument,
            place: self.span,
            whole: self.ty,
        }
    }

    pub(super) fn passed_local(&self) -> Option<BindingId> {
        self.local
    }

    fn local(value: &TypedExpr) -> Option<BindingId> {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => Some(*binding),
            _ => None,
        }
    }
}
