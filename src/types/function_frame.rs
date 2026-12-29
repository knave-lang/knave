use super::recur_target::RecurTarget;
use super::returned_call::ReturnedCall;
use super::try_target::TryTarget;
use crate::core::Expr;

pub(super) struct FunctionFrame {
    recur_target: RecurTarget,
    try_target: TryTarget,
    returned_call: Option<ReturnedCall>,
}

impl FunctionFrame {
    pub(super) fn new(recur_target: RecurTarget, returned_call: Option<ReturnedCall>) -> Self {
        Self {
            try_target: TryTarget {
                returns: recur_target.result.clone(),
            },
            recur_target,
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
