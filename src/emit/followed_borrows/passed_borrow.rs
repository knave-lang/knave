use super::place_reads::PlaceReads;
use crate::emit::owner_rules::OwnerRules;
use crate::ownership::CarriedType;
use crate::types::{Borrow, TypedArgument};

pub struct PassedBorrow<'r, 'p, 'a> {
    reads: PlaceReads<'r, 'p>,
    argument: &'a TypedArgument,
}

impl<'r, 'p, 'a> PassedBorrow<'r, 'p, 'a> {
    pub fn of(rules: &'r OwnerRules<'p>, argument: &'a TypedArgument) -> Self {
        Self {
            reads: PlaceReads::new(rules),
            argument,
        }
    }

    pub fn around(&self, carried: CarriedType) -> CarriedType {
        match self.argument.borrow {
            Borrow::Shared | Borrow::Mutable => carried.borrowed(),
            _ => (0..self.dereferenced_layers()).fold(carried, |carried, _| carried.dereferenced()),
        }
    }

    fn dereferenced_layers(&self) -> usize {
        let layers = match self.argument.borrow {
            Borrow::Deref(layers) => layers,
            _ => (self.argument.layers_collapsed_onto_a_shared_reference()).unwrap_or(0),
        };
        layers.saturating_sub(
            self.reads
                .references_that_rust_leaves_out(&self.argument.value),
        )
    }
}
