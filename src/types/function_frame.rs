use super::recur_target::RecurTarget;
use super::returned_call::ReturnedCall;
use super::try_target::TryTarget;
use super::ty::Type;
use crate::core::Expr;

pub(super) struct FunctionFrame {
    recur_target: RecurTarget,
    try_target: TryTarget,
    returned_call: Option<ReturnedCall>,
}

impl FunctionFrame {
    pub(super) fn new(
        parameters: Vec<Type>,
        result: Type,
        returned_call: Option<ReturnedCall>,
    ) -> Self {
        Self {
            try_target: TryTarget {
                returns: result.clone(),
            },
            recur_target: RecurTarget { parameters, result },
            returned_call,
        }
    }

    pub(super) fn recur_target(&self) -> &RecurTarget {
        &self.recur_target
    }

    pub(super) fn returned_parameter_positions(&self, arguments: &[Expr]) -> &[usize] {
        (self.returned_call.as_ref()).map_or(&[], |call| call.parameter_positions(arguments))
    }

    pub(super) fn try_target(&self) -> &TryTarget {
        &self.try_target
    }
}
