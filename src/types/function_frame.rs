use super::recur_target::RecurTarget;
use super::returned_parameters::ReturnedParameters;
use super::try_target::TryTarget;
use super::ty::Type;
use crate::core::Expr;

pub(super) struct FunctionFrame {
    recur_target: RecurTarget,
    try_target: TryTarget,
    returned_parameters: ReturnedParameters,
}

impl FunctionFrame {
    pub(super) fn new(
        parameters: Vec<Type>,
        result: Type,
        returned_parameters: ReturnedParameters,
    ) -> Self {
        Self {
            try_target: TryTarget {
                returns: result.clone(),
            },
            recur_target: RecurTarget { parameters, result },
            returned_parameters,
        }
    }

    pub(super) fn recur_target(&self) -> &RecurTarget {
        &self.recur_target
    }

    pub(super) fn returns_parameter(&self, argument: &Expr) -> bool {
        self.returned_parameters.contain(argument)
    }

    pub(super) fn try_target(&self) -> &TryTarget {
        &self.try_target
    }
}
