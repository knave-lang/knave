use super::demand::{Demand, Head, Settling};
use super::fixity::Fixity;
use super::generic_positions::GenericPositions;
use super::signature_slot::SignatureSlot;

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
        (positions.at(SignatureSlot::Result).iter())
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
        let generics = self.positions.map_or(&[][..], |positions| {
            positions.at(SignatureSlot::Parameter(position))
        });
        (generics.iter())
            .map(|generic| self.demand_of_generic(*generic, position, outer))
            .reduce(Demand::combined)
            .unwrap_or(Demand::SETTLED)
    }

    fn demand_of_generic(&self, generic: usize, position: usize, outer: Demand) -> Demand {
        let through_result = self.demand_through_result(generic, position, outer);
        if let Some(demand) = through_result
            && demand.settling() == Settling::Settled
            && demand.head() != Head::Read
        {
            return demand;
        }
        let anchor = (self.anchor(generic))
            .filter(|anchor| *anchor != position)
            .map(|anchor| self.fixities[anchor]);
        match anchor {
            Some(Fixity::Evident) => Demand::SETTLED,
            Some(Fixity::FallbackLiteral) => Self::demand_beside_a_literal(through_result),
            Some(Fixity::Derived | Fixity::OpenCall) => Demand::of(Settling::Linked),
            _ => through_result.unwrap_or(Demand::OPEN),
        }
    }

    fn demand_beside_a_literal(through_result: Option<Demand>) -> Demand {
        let outer = through_result.unwrap_or(Demand::OPEN);
        Demand::of(outer.settling().beside_a_literal()).with_head(outer.head())
    }

    fn demand_through_result(
        &self,
        generic: usize,
        position: usize,
        outer: Demand,
    ) -> Option<Demand> {
        let positions =
            (self.positions).filter(|each| each.at(SignatureSlot::Result).contains(&generic))?;
        Some(
            if positions.whole_at(SignatureSlot::Result) != Some(generic) {
                outer.with_head(outer.head().of_component())
            } else if positions.whole_at(SignatureSlot::Parameter(position)) == Some(generic) {
                outer
            } else {
                outer.of_opened()
            },
        )
    }

    fn anchor(&self, generic: usize) -> Option<usize> {
        let positions = self.positions?;
        (0..self.fixities.len())
            .filter(|position| {
                positions
                    .at(SignatureSlot::Parameter(*position))
                    .contains(&generic)
            })
            .min_by_key(|position| self.fixities[*position])
    }
}
