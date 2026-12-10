use super::recur_target::RecurTarget;
use super::try_target::TryTarget;
use super::ty::Type;

pub(super) struct FunctionFrame {
    recur_target: RecurTarget,
    try_target: TryTarget,
}

impl FunctionFrame {
    pub(super) fn new(parameters: Vec<Type>, result: Type) -> Self {
        Self {
            try_target: TryTarget {
                returns: result.clone(),
            },
            recur_target: RecurTarget { parameters, result },
        }
    }

    pub(super) fn recur_target(&self) -> &RecurTarget {
        &self.recur_target
    }

    pub(super) fn try_target(&self) -> &TryTarget {
        &self.try_target
    }
}
