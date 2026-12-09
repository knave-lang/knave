use super::bound_locals::BoundLocals;
use super::kept_temporary_problems::KeptUntil;
use super::lent_temporary::KeptCall;
use crate::core::BindingId;
use crate::types::{TypedBinder, TypedExpr, TypedLambda};

#[derive(Clone, Copy)]
pub enum ResultScope<'o, 'p> {
    Statement,
    ReturnedByFunction(&'p TypedLambda, &'o BoundLocals<'o, 'p, 'p>),
    ReturnedByClosure(&'o BoundLocals<'o, 'p, 'p>),
}

impl<'o, 'p> ResultScope<'o, 'p> {
    pub fn outliving_value_to_walk<'e>(self, call: KeptCall<'e>) -> Option<&'e TypedExpr> {
        match self {
            Self::Statement => Some(call.outliving),
            Self::ReturnedByFunction(..) | Self::ReturnedByClosure(_) => None,
        }
    }

    pub fn kept_until(self) -> KeptUntil {
        match self {
            Self::Statement => KeptUntil::StatementEnd,
            Self::ReturnedByFunction(..) | Self::ReturnedByClosure(_) => KeptUntil::FunctionReturn,
        }
    }

    pub fn function_locals(self) -> Option<&'o BoundLocals<'o, 'p, 'p>> {
        match self {
            Self::Statement => None,
            Self::ReturnedByFunction(_, locals) | Self::ReturnedByClosure(locals) => Some(locals),
        }
    }

    pub fn outlived_by(self, local: BindingId, bound_in_value: &BoundLocals) -> bool {
        match self {
            Self::Statement => !bound_in_value.binds(local),
            Self::ReturnedByFunction(function, _) => function
                .params
                .iter()
                .any(|parameter| parameter.binding == local && Self::has_inferred_mode(parameter)),
            Self::ReturnedByClosure(_) => false,
        }
    }

    fn has_inferred_mode(parameter: &TypedBinder) -> bool {
        !parameter.annotated
    }
}
