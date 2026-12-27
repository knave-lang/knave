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
            _ => (0..self.dereferenced_layers()).fold(carried, |carried, _| carried.dereferenced()),
        }
    }

    pub fn is_read_through(&self) -> bool {
        self.dereferenced_layers() > 0
    }

    fn dereferenced_layers(&self) -> usize {
        match self.argument.borrow {
            Borrow::Deref(layers) => layers,
            _ => (self.argument.layers_collapsed_onto_a_shared_reference()).unwrap_or(0),
        }
    }
}
