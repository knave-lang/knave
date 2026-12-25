use super::arrival::Arrival;
use super::demand::Demand;
use super::fixity::Fixity;
use super::generic_positions::GenericPositions;
use super::need::{Head, Settling};
use super::signature_slot::SignatureSlot;
use crate::core::BindingId;

pub(super) struct TypeFlow<'g> {
    positions: Option<&'g GenericPositions>,
    fixities: Vec<Fixity>,
    open_locals: Vec<Option<BindingId>>,
}

impl<'g> TypeFlow<'g> {
    pub(super) fn new(positions: Option<&'g GenericPositions>, fixities: Vec<Fixity>) -> Self {
        Self {
            positions,
            fixities,
            open_locals: Vec::new(),
        }
    }

    pub(super) fn beside(self, open_locals: Vec<Option<BindingId>>) -> Self {
        Self {
            open_locals,
            ..self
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
            .reduce(Self::combined)
            .unwrap_or(Demand::SETTLED)
    }

    fn combined(first: Demand, second: Demand) -> Demand {
        let (one, other) = (first.need(), second.need());
        Demand::of(one.settling().max(other.settling()))
            .with_head(one.head().max(other.head()))
            .arriving(first.arrival().max(second.arrival()))
    }

    fn demand_of_generic(&self, generic: usize, position: usize, outer: Demand) -> Demand {
        let through_result = self.demand_through_result(generic, position, outer);
        if let Some(demand) = through_result
            && Self::settles_at_once(demand)
        {
            return demand;
        }
        (self.anchor(generic))
            .filter(|anchor| *anchor != position)
            .and_then(|anchor| self.demand_beside(anchor, through_result))
            .or(through_result)
            .unwrap_or_else(|| self.demand_beside_an_open_local(generic, position))
    }

    fn settles_at_once(demand: Demand) -> bool {
        let need = demand.need();
        need.settling() == Settling::Settled
            && !need.head().is_read()
            && demand.arrival() == Arrival::Now
    }

    fn demand_beside(&self, anchor: usize, through_result: Option<Demand>) -> Option<Demand> {
        let arrival = Arrival::Beside(anchor);
        match self.fixities[anchor] {
            Fixity::Evident => Some(Demand::SETTLED.arriving(arrival)),
            Fixity::FallbackLiteral => Some(Self::demand_beside_a_literal(through_result, arrival)),
            Fixity::Derived | Fixity::OpenCall => Some(Demand::of(Settling::Linked)),
            Fixity::Literal | Fixity::Unfixed => None,
        }
    }

    fn demand_beside_an_open_local(&self, generic: usize, position: usize) -> Demand {
        (self.parameters_of(generic))
            .filter(|other| *other != position)
            .find_map(|other| {
                let local = self.open_locals.get(other).copied().flatten()?;
                Some(
                    Demand::of(Settling::Waits(local))
                        .with_head(Head::Part)
                        .arriving(Arrival::Beside(other)),
                )
            })
            .unwrap_or(Demand::OPEN)
    }

    fn demand_beside_a_literal(through_result: Option<Demand>, literal: Arrival) -> Demand {
        let outer = through_result.unwrap_or(Demand::OPEN);
        let arrival = match outer.need().settling() {
            Settling::Literal => outer.arrival().min(literal),
            _ => literal,
        };
        Demand::of(outer.need().settling().beside_a_literal())
            .with_head(outer.need().head().known())
            .arriving(arrival)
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
                outer.with_head(outer.need().head().of_component())
            } else if positions.whole_at(SignatureSlot::Parameter(position)) == Some(generic) {
                outer
            } else {
                outer.of_opened()
            },
        )
    }

    fn anchor(&self, generic: usize) -> Option<usize> {
        (self.parameters_of(generic)).min_by_key(|position| self.fixities[*position])
    }

    fn parameters_of(&self, generic: usize) -> impl Iterator<Item = usize> + '_ {
        (0..self.fixities.len()).filter(move |position| {
            self.positions.is_some_and(|positions| {
                (positions.at(SignatureSlot::Parameter(*position))).contains(&generic)
            })
        })
    }
}
