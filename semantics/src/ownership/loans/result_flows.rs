use super::held_value::HeldValue;
use super::holdings::Holdings;
use super::lending::Lending;
use super::loan_kind::SharedLoan;
use super::loan_table::LoanTable;
use super::place_access::PlaceAccess;
use super::point_graph::PointGraph;
use super::value_regions::ValueRegions;
use crate::ownership::loan_slots::Slot;

pub struct ResultFlows<'b> {
    loans: &'b LoanTable,
    regions: &'b ValueRegions,
    returned: &'b Holdings,
    graph: &'b PointGraph,
}

impl<'b> ResultFlows<'b> {
    const MOST_VALUES: usize = 64;

    pub fn new(
        (loans, regions): (&'b LoanTable, &'b ValueRegions),
        returned: &'b Holdings,
        graph: &'b PointGraph,
    ) -> Self {
        Self {
            loans,
            regions,
            returned,
            graph,
        }
    }

    pub fn lendings(&self) -> impl Iterator<Item = (Slot, &'b Lending)> + '_ {
        (self.regions.slotted(self.returned))
            .filter_map(|(slot, loan)| Some((slot, self.loans.place(loan)?.lending())))
    }

    pub fn values(&self) -> Option<Vec<HeldValue>> {
        let mut found: Vec<HeldValue> = self.returned.known().values().collect();
        let mut next = 0;
        while let Some(value) = found.get(next).copied() {
            next += 1;
            for source in self.regions.sources(value.binding()) {
                let held = source.moved(value.placement());
                if let Some(held) = held.filter(|held| !found.contains(held)) {
                    found.push(held);
                }
            }
            if found.len() > Self::MOST_VALUES {
                return None;
            }
        }
        Some(found)
    }

    pub fn change_one_of(&self, values: &[HeldValue]) -> bool {
        (self.graph.points())
            .flat_map(|(_, facts)| facts.accesses())
            .filter(|access| Self::changes_its_place(access))
            .any(|access| {
                let changed = access.place().root();
                values.iter().any(|value| value.binding() == changed)
            })
    }

    fn changes_its_place(access: &PlaceAccess) -> bool {
        (access.excluding(access.place(), &SharedLoan))
            .is_some_and(|access| access.changes_the_place())
    }
}
