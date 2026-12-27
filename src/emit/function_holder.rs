use crate::types::{PassedCall, Type, TypedExpr, TypedExprKind, WrittenBorrows};

pub(super) struct FunctionHolder<'e> {
    callee: &'e TypedExpr,
    position: usize,
    parameter: &'e Type,
    value: &'e TypedExpr,
}

impl<'e> FunctionHolder<'e> {
    pub(super) fn of(call: PassedCall<'e>, position: usize) -> Option<Self> {
        let parameter = call.callee.ty.parameters()?.get(position)?;
        let value = WrittenBorrows::beneath_every_layer(&call.arguments[position].value);
        let holds_a_function = parameter.holds_function()
            && !matches!(parameter.referent(), Type::Function(..))
            && !matches!(value.kind, TypedExprKind::Leaf(_));
        holds_a_function.then_some(Self {
            callee: call.callee,
            position,
            parameter,
            value,
        })
    }

    pub(super) fn callee(&self) -> &'e TypedExpr {
        self.callee
    }

    pub(super) fn position(&self) -> usize {
        self.position
    }

    pub(super) fn value(&self) -> &'e TypedExpr {
        self.value
    }

    pub(super) fn parameter(&self) -> Type {
        self.parameter.without_written_lifetimes()
    }
}
