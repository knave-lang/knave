use super::bound_locals::BoundLocals;
use super::kept_call::KeptCall;
use super::kept_temporary_problems::{KeptUntil, KeptValue, WrittenParameterUse};
use super::owned_parameters::OwnedParameters;
use super::owned_values::OwnedValues;
use super::parameter_owner::ParameterOwner;
use crate::core::BindingId;
use crate::types::{TypedBinder, TypedExpr, TypedLambda};

#[derive(Clone, Copy)]
pub enum ResultScope<'o, 'p> {
    Statement,
    ReturnedByFunction(&'p TypedLambda, &'o BoundLocals<'o, 'p, 'p>),
    ReturnedByClosure(&'p TypedLambda, &'o BoundLocals<'o, 'p, 'p>),
}

impl<'o, 'p> ResultScope<'o, 'p> {
    pub fn outliving_value_to_walk<'e>(self, call: KeptCall<'e>) -> Option<&'e TypedExpr> {
        match self {
            Self::Statement => Some(call.outliving),
            Self::ReturnedByFunction(..) | Self::ReturnedByClosure(..) => None,
        }
    }

    pub fn kept_until(self) -> KeptUntil {
        match self {
            Self::Statement => KeptUntil::StatementEnd,
            Self::ReturnedByFunction(..) | Self::ReturnedByClosure(..) => KeptUntil::FunctionReturn,
        }
    }

    pub fn function_locals(self) -> Option<&'o BoundLocals<'o, 'p, 'p>> {
        match self {
            Self::Statement => None,
            Self::ReturnedByFunction(_, locals) | Self::ReturnedByClosure(_, locals) => {
                Some(locals)
            }
        }
    }

    pub fn outlived_by(self, local: BindingId, bound_in_value: &BoundLocals) -> bool {
        match self {
            Self::Statement => !bound_in_value.binds(local),
            Self::ReturnedByFunction(function, _) => function
                .params
                .iter()
                .any(|parameter| parameter.binding == local && Self::has_inferred_mode(parameter)),
            Self::ReturnedByClosure(..) => false,
        }
    }

    pub fn owned_parameters(self) -> OwnedParameters {
        match self {
            Self::ReturnedByClosure(closure, _) => OwnedParameters::of(closure),
            Self::ReturnedByFunction(function, _) => OwnedParameters::written(function),
            Self::Statement => OwnedParameters::default(),
        }
    }

    pub fn kept_owned_parameter(self, name: &str) -> KeptValue {
        match self {
            Self::ReturnedByFunction(..) => {
                KeptValue::WrittenOwnedParameter(WrittenParameterUse::Itself(name.to_string()))
            }
            Self::Statement | Self::ReturnedByClosure(..) => KeptValue::OwnedParameter,
        }
    }

    pub fn kept_local_of_owned_parameter(self, name: &str) -> KeptValue {
        match self {
            Self::ReturnedByFunction(..) => KeptValue::WrittenOwnedParameter(
                WrittenParameterUse::MovedIntoLocal(name.to_string()),
            ),
            Self::Statement | Self::ReturnedByClosure(..) => KeptValue::OwnedParameter,
        }
    }

    pub(super) fn owned_values(self) -> Option<OwnedValues<'p>> {
        match self {
            Self::Statement => None,
            Self::ReturnedByFunction(function, _) => {
                Some(OwnedValues::new(function, ParameterOwner::Function))
            }
            Self::ReturnedByClosure(closure, _) => {
                Some(OwnedValues::new(closure, ParameterOwner::Closure))
            }
        }
    }

    fn has_inferred_mode(parameter: &TypedBinder) -> bool {
        !parameter.annotated
    }
}
