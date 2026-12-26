use crate::core::BindingId;
use crate::types::ty::Type;
use crate::types::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind};

pub struct ArgumentChange<'t> {
    value: &'t TypedExpr,
}

impl<'t> ArgumentChange<'t> {
    pub fn of(argument: &'t TypedArgument) -> Option<Self> {
        let is_changed =
            argument.borrow == Borrow::Mutable || matches!(argument.value.ty, Type::Mut(..));
        is_changed.then_some(Self {
            value: &argument.value,
        })
    }

    pub fn root(&self) -> Option<BindingId> {
        match &self.value.kind {
            TypedExprKind::Borrow(_, place) => place.place_root(),
            _ => self.value.place_root(),
        }
    }

    pub fn ty(&self) -> &'t Type {
        match &self.value.ty {
            Type::Mut(_, changed) => changed,
            ty => ty,
        }
    }
}
