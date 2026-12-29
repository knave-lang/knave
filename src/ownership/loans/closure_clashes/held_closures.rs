use super::sure_operands::SureOperands;
use crate::core::BindingId;
use crate::types::{
    PassedCall, Type, TypedArgument, TypedControl, TypedExpr, TypedExprKind, TypedLambda,
    TypedLeaf, TypedProgram,
};

pub struct HeldClosures<'r, 'p> {
    program: &'p TypedProgram,
    operands: &'r SureOperands<'p>,
}

impl<'r, 'p> HeldClosures<'r, 'p> {
    pub fn new(program: &'p TypedProgram, operands: &'r SureOperands<'p>) -> Self {
        Self { program, operands }
    }

    pub fn held_by<'e>(&self, value: &'e TypedExpr) -> Option<&'e TypedLambda> {
        match &value.kind {
            TypedExprKind::Fn(closure) => Some(closure),
            _ => self.returned_by(value),
        }
    }

    pub fn returned_by<'e>(&self, value: &'e TypedExpr) -> Option<&'e TypedLambda> {
        let TypedExprKind::Call(callee, arguments) = &value.kind else {
            return None;
        };
        if self.is_vector_of(value, arguments) {
            return self.returned_by(&arguments[0].value);
        }
        let position = self.returned_parameter(&PassedCall { callee, arguments })?;
        self.held_by(&arguments[position].value)
    }

    fn is_vector_of(&self, value: &TypedExpr, arguments: &[TypedArgument]) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        matches!((&value.ty, arguments), (Type::Named(vector, items), [item])
            if rust_types.is_vector(*vector) && *items == [item.value.ty.clone()])
    }

    fn returned_parameter(&self, call: &PassedCall<'_>) -> Option<usize> {
        let (_, function) = self.operands.called_function(call.callee)?.with_lambda()?;
        let returned = Self::returned_local(function.body.tail()?)?;
        let stored = self.operands.stored_functions();
        (function.params.iter()).position(|parameter| {
            parameter.binding == returned
                && matches!(parameter.ty, Type::Function(..))
                && !stored.contains(&returned)
        })
    }

    fn returned_local(value: &TypedExpr) -> Option<BindingId> {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => Some(*binding),
            TypedExprKind::Control(TypedControl::Block(block)) => {
                Self::returned_local(block.tail()?)
            }
            _ => None,
        }
    }
}
