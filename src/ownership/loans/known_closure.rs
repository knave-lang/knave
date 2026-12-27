use super::held_value::HeldValue;
use super::holdings::Holdings;
use super::lifetime_sharing::LifetimeSharing;
use crate::ownership::result_ties::ResultTies;
use crate::types::{Type, TypedLambda};

#[derive(Clone, Copy)]
pub struct KnownClosure<'w> {
    pub lambda: &'w TypedLambda,
    pub ty: &'w Type,
    pub sharing: LifetimeSharing,
}

impl KnownClosure<'_> {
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
