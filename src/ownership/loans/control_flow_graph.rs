use super::indexed_points::IndexedPoints;
use super::place_access::PlaceAccess;
use super::point_graph::PointGraph;
use super::point_id::PointId;
use super::point_lists::PointLists;
use super::received_loan::ReceivedLoan;
use super::value_events::ValueEvents;

pub struct ControlFlowGraph {
    points: usize,
    values: ValueEvents,
    received: PointLists<ReceivedLoan>,
    accesses: PointLists<PlaceAccess>,
    successors: PointLists<PointId>,
}

impl Default for ControlFlowGraph {
    fn default() -> Self {
        Self {
            points: 1,
            values: ValueEvents::default(),
            received: PointLists::default(),
            accesses: PointLists::default(),
            successors: PointLists::default(),
        }
    }
}

impl ControlFlowGraph {
    pub fn join(&mut self, before: &[PointId]) -> PointId {
        let after = PointId::new(self.points);
        self.points += 1;
        for point in before {
            self.link(*point, after);
        }
        after
    }

    pub fn link(&mut self, before: PointId, after: PointId) {
        self.successors.push(before, after);
    }

    pub fn values(&mut self) -> &mut ValueEvents {
        &mut self.values
    }

    pub fn receive(&mut self, point: PointId, loans: impl IntoIterator<Item = ReceivedLoan>) {
        for loan in loans {
            self.received.push(point, loan);
        }
    }

    pub fn upcoming(&self) -> PointId {
        PointId::new(self.points)
    }

    pub fn access(&mut self, point: PointId, access: PlaceAccess) {
        self.accesses.push(point, access);
    }

    pub fn finished(self) -> PointGraph {
        let points = self.points;
        let (values, drops) = self.values.indexed(points);
        PointGraph::new(IndexedPoints {
            values,
            drops,
            received: self.received.indexed(points),
            accesses: self.accesses.indexed(points),
            successors: self.successors.indexed(points),
        })
    }
}
