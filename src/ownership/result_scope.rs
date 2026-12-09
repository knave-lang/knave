use super::bound_locals::BoundLocals;
use super::kept_temporary_problems::KeptUntil;
use crate::core::BindingId;
use crate::types::{TypedBinder, TypedLambda};

#[derive(Clone, Copy)]
pub enum ResultScope<'e> {
    Statement,
    ReturnedByFunction(&'e TypedLambda),
    ReturnedByClosure,
}

impl ResultScope<'_> {
    pub fn kept_until(self) -> KeptUntil {
        match self {
            Self::Statement => KeptUntil::StatementEnd,
            Self::ReturnedByFunction(_) | Self::ReturnedByClosure => KeptUntil::FunctionReturn,
        }
    }

    pub fn outlived_by(self, local: BindingId, bound_in_value: &BoundLocals) -> bool {
        match self {
            Self::Statement => !bound_in_value.binds(local),
            Self::ReturnedByFunction(function) => function
                .params
                .iter()
                .any(|parameter| parameter.binding == local && Self::has_inferred_mode(parameter)),
            Self::ReturnedByClosure => false,
        }
    }

    fn has_inferred_mode(parameter: &TypedBinder) -> bool {
        !parameter.annotated
    }
}
