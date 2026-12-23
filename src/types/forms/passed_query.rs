use crate::types::ty::Type;
use crate::types::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind};

pub(super) struct PassedQuery<'c> {
    argument: &'c TypedArgument,
}

impl<'c> PassedQuery<'c> {
    const POSITION: usize = 1;

    pub(super) fn of(call: &'c TypedExpr) -> Self {
        let arguments = match &call.kind {
            TypedExprKind::Call(_, arguments) => arguments,
            TypedExprKind::Assign(assignment) => &assignment.arguments,
            _ => unreachable!("a map access types as a call or an assignment"),
        };
        Self {
            argument: &arguments[Self::POSITION],
        }
    }

    pub(super) fn type_for(&self, parameter: Type) -> Type {
        match self.argument.borrow {
            Borrow::Shared => self.argument.value.ty.clone(),
            _ => parameter,
        }
    }
}
