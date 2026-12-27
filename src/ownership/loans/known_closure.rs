use super::held_value::HeldValue;
use super::holdings::Holdings;
use super::lifetime_sharing::LifetimeSharing;
use crate::ownership::result_ties::ResultTies;
use crate::types::{Type, TypedLambda};

#[derive(Clone, Copy)]
pub struct KnownClosure<'w> {
    lambda: &'w TypedLambda,
    ty: &'w Type,
    sharing: LifetimeSharing,
}

impl<'w> KnownClosure<'w> {
    pub fn called_where_built(lambda: &'w TypedLambda, ty: &'w Type) -> Self {
        Self {
            lambda,
            ty,
            sharing: LifetimeSharing::Separate,
        }
    }

    pub fn called_by_name(self) -> Self {
        Self {
            sharing: LifetimeSharing::Shared,
            ..self
        }
    }

    pub fn lambda(&self) -> &'w TypedLambda {
        self.lambda
    }

    pub fn sharing(&self) -> LifetimeSharing {
        self.sharing
    }

    pub fn kept_whole(&self, ties: &ResultTies<'_>) -> Holdings {
        match self.sharing {
            LifetimeSharing::Separate => Holdings::default(),
            LifetimeSharing::Shared => ties
                .closure_parameters_reaching_the_result(self.lambda, self.ty)
                .map(|parameter| Holdings::from(HeldValue::of(parameter)))
                .fold(Holdings::default(), Holdings::merged),
        }
    }
}
