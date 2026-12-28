use rustc_hash::FxHashSet;

use super::access::Access;
use super::loan_kind::SharedLoan;
use super::loans_beside_closures::LoansBesideClosures;
use super::place_access::PlaceAccess;
use super::point_facts::PointFacts;
use super::point_graph::PointGraph;
use super::point_id::PointId;
use crate::core::BindingId;

pub struct FilledLocals<'b> {
    graph: &'b PointGraph,
    template_calls: FxHashSet<PointId>,
}

impl<'b> FilledLocals<'b> {
    pub fn beside(beside: &LoansBesideClosures<'b>) -> Self {
        Self {
            graph: beside.graph,
            template_calls: (beside.calls.iter())
                .filter(|(call, _)| call.is_template_call())
                .map(|(call, _)| call.made_at())
                .collect(),
        }
    }

    pub fn may_hold_a_value_at(&self, point: PointId, local: BindingId) -> bool {
        let fills = (self.graph.points())
            .filter(|(_, facts)| self.fills(facts, local))
            .map(|(point, _)| point);
        (self.graph)
            .reached_after(fills, |point| self.empties(point, local))
            .contains(&point)
    }

    fn fills(&self, facts: &PointFacts<'_>, local: BindingId) -> bool {
        self.graph.defines(facts.point(), local)
            || (facts.accesses().iter())
                .filter(|access| access.place().root() == local)
                .any(|access| Self::changing(access).is_some_and(Access::fills_the_place))
    }

    fn empties(&self, point: PointId, local: BindingId) -> bool {
        !self.template_calls.contains(&point)
            && (self.graph.facts(point).accesses().iter())
                .filter(|access| access.place().is_all_of(local))
                .any(|access| Self::changing(access).is_some_and(Access::takes_the_place))
    }

    fn changing(access: &PlaceAccess) -> Option<&'static dyn Access> {
        access.excluding(access.place(), &SharedLoan)
    }
}
