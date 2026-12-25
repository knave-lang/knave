use std::collections::BTreeSet;

use rustc_hash::FxHashSet;

use super::followed_flow::FollowedFlow;
use super::holdings::Holdings;
use super::live_values::LiveValues;
use super::loan_id::LoanId;
use super::loan_table::LoanTable;
use super::point_graph::PointGraph;
use super::point_id::PointId;
use super::value_write::ValueWrite;
use crate::core::BindingId;

pub struct LoanReach<'b> {
    pub graph: &'b PointGraph,
    pub loans: &'b LoanTable,
    pub flow: &'b FollowedFlow<'b>,
    pub values: &'b LiveValues,
}

struct CarryingWrite<'b> {
    write: &'b ValueWrite,
    lent: BTreeSet<LoanId>,
    sources: BTreeSet<BindingId>,
}

impl CarryingWrite<'_> {
    fn reads(&self, value: BindingId, point: PointId) -> bool {
        self.write.point == point && self.sources.contains(&value)
    }
}

type HeldPoint = (BindingId, PointId);

impl LoanReach<'_> {
    pub fn followed_loans(&self) -> BTreeSet<LoanId> {
        (self.flow.replaced_loans())
            .flat_map(|loan| self.loans_on_the_place_of(loan))
            .collect()
    }

    pub fn followed_values(&self) -> BTreeSet<BindingId> {
        self.flow.written_values()
    }

    pub fn of(&self, loan: LoanId) -> FxHashSet<HeldPoint> {
        let same_place = self.loans_on_the_place_of(loan);
        self.reached_from(loan, &self.writes_carrying(&same_place))
    }

    fn loans_on_the_place_of(&self, loan: LoanId) -> BTreeSet<LoanId> {
        let lent = self.loans.loan(loan).lending().access();
        (self.loans.ids())
            .filter(|other| (self.loans.loan(*other).lending().lent()).overlaps(lent.place()))
            .collect()
    }

    fn writes_carrying(&self, loans: &BTreeSet<LoanId>) -> Vec<CarryingWrite<'_>> {
        (self.flow.writes())
            .map(|write| CarryingWrite {
                write,
                lent: write.held.loans().map(|(_, lent)| lent).collect(),
                sources: self.sources_holding(loans, &write.held),
            })
            .collect()
    }

    fn sources_holding(&self, loans: &BTreeSet<LoanId>, held: &Holdings) -> BTreeSet<BindingId> {
        held.values()
            .filter(|value| {
                let through = self.flow.loans_held_by(&Holdings::from(*value));
                !through.is_disjoint(loans)
            })
            .map(|value| value.binding())
            .collect()
    }

    fn reached_from(&self, loan: LoanId, writes: &[CarryingWrite<'_>]) -> FxHashSet<HeldPoint> {
        let region = Self::region_of(loan, writes);
        let mut reached = FxHashSet::default();
        let mut pending: Vec<HeldPoint> = (writes.iter())
            .filter(|carrying| carrying.lent.contains(&loan))
            .flat_map(|carrying| self.received_from(carrying.write, &region))
            .collect();
        while let Some((value, point)) = pending.pop() {
            if reached.insert((value, point)) {
                pending.extend(self.kept_past(value, point));
                pending.extend(self.shared_with(value, point, &region));
                pending.extend(
                    (writes.iter())
                        .filter(|carrying| carrying.reads(value, point))
                        .flat_map(|carrying| self.received_from(carrying.write, &region)),
                );
            }
        }
        reached
    }

    fn region_of(loan: LoanId, writes: &[CarryingWrite<'_>]) -> BTreeSet<BindingId> {
        let mut region = BTreeSet::new();
        while let Some(carrying) = writes.iter().find(|carrying| {
            let receives = carrying.lent.contains(&loan) || !carrying.sources.is_disjoint(&region);
            receives && !region.contains(&carrying.write.binding)
        }) {
            region.insert(carrying.write.binding);
        }
        region
    }

    fn received_from(&self, write: &ValueWrite, region: &BTreeSet<BindingId>) -> Vec<HeldPoint> {
        (self.graph.successors(write.point))
            .flat_map(|next| Self::held_at(next, region))
            .collect()
    }

    fn kept_past(&self, value: BindingId, point: PointId) -> Vec<HeldPoint> {
        if self.graph.defines(point, value) {
            Vec::new()
        } else {
            (self.graph.successors(point))
                .map(|next| (value, next))
                .collect()
        }
    }

    fn shared_with(
        &self,
        value: BindingId,
        point: PointId,
        region: &BTreeSet<BindingId>,
    ) -> Vec<HeldPoint> {
        if self.values.holds_before(point, value) {
            Self::held_at(point, region).collect()
        } else {
            Vec::new()
        }
    }

    fn held_at(
        point: PointId,
        region: &BTreeSet<BindingId>,
    ) -> impl Iterator<Item = HeldPoint> + '_ {
        region.iter().map(move |value| (*value, point))
    }
}
