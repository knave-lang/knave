use super::indexed_points::IndexedPoints;
use super::place_access::PlaceAccess;
use super::point_id::PointId;
use super::received_loan::ReceivedLoan;

pub struct PointFacts<'p> {
    facts: &'p IndexedPoints,
    point: PointId,
}

impl<'p> PointFacts<'p> {
    pub fn new(facts: &'p IndexedPoints, point: PointId) -> Self {
        Self { facts, point }
    }

    pub fn point(&self) -> PointId {
        self.point
    }

    pub fn received(&self) -> &'p [ReceivedLoan] {
        self.facts.received.at(self.point)
    }

    pub fn accesses(&self) -> &'p [PlaceAccess] {
        self.facts.accesses.at(self.point)
    }

    pub fn successors(&self) -> impl Iterator<Item = PointId> + 'p {
        self.facts.successors.at(self.point).iter().copied()
    }
}
