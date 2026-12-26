use crate::ownership::CarriedType;
use crate::types::{Borrow, TypedArgument};

pub struct PassedBorrow<'a> {
    argument: &'a TypedArgument,
}

impl<'a> PassedBorrow<'a> {
    pub fn of(argument: &'a TypedArgument) -> Self {
        Self { argument }
    }

    pub fn around(&self, carried: CarriedType) -> CarriedType {
        match self.argument.borrow {
            Borrow::Shared | Borrow::Mutable => carried.borrowed(),
            _ => carried,
        }
    }
}
