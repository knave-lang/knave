use super::demand::{Demand, Settling};
use super::fixity::Fixity;
use super::generic_positions::GenericPositions;

pub(super) struct TypeFlow<'g> {
    positions: Option<&'g GenericPositions>,
    fixities: Vec<Fixity>,
}

impl<'g> TypeFlow<'g> {
    pub(super) fn new(positions: Option<&'g GenericPositions>, fixities: Vec<Fixity>) -> Self {
        Self {
            positions,
            fixities,
        }
    }

    pub(super) fn result_fixity(&self) -> Fixity {
        let Some(positions) = self.positions else {
            return Fixity::Evident;
        };
        (positions.in_result().iter())
            .map(|generic| {
                (self.anchor(*generic)).map_or(Fixity::Unfixed, |anchor| self.fixities[anchor])
            })
            .max()
            .unwrap_or(Fixity::Evident)
    }

    pub(super) fn demands(&self, outer: Demand) -> Vec<Demand> {
        (0..self.fixities.len())
            .map(|position| self.demand(position, outer))
            .collect()
    }

    fn demand(&self, position: usize, outer: Demand) -> Demand {
        let generics = self
            .positions
            .map_or(&[][..], |positions| positions.at(position));
        (generics.iter())
            .map(|generic| self.demand_of_generic(*generic, position, outer))
            .fold(Demand::SETTLED, Demand::stricter)
    }

    fn demand_of_generic(&self, generic: usize, position: usize, outer: Demand) -> Demand {
        let is_in_result =
            (self.positions).is_some_and(|positions| positions.in_result().contains(&generic));
        if is_in_result && outer.settling == Settling::Settled {
            return outer;
        }
        let anchor = (self.anchor(generic))
            .filter(|anchor| *anchor != position)
            .map(|anchor| self.fixities[anchor]);
        match anchor {
            Some(Fixity::Evident) => Demand::SETTLED,
            Some(Fixity::Derived | Fixity::OpenCall) => Demand::of(Settling::Linked),
            _ if is_in_result => outer,
            _ => Demand::OPEN,
        }
    }

    fn anchor(&self, generic: usize) -> Option<usize> {
        let positions = self.positions?;
        (0..self.fixities.len())
            .filter(|position| positions.at(*position).contains(&generic))
            .min_by_key(|position| self.fixities[*position])
    }
}
