use super::outlived_loans::{OutlivedLoan, OutlivedLoans};
use crate::ownership::loans::body_record::BodyRecord;
use crate::ownership::loans::outlived_binder::OutlivedBinder;
use crate::ownership::loans::point_graph::PointGraph;

pub struct OutlivedValues<'b, 'w> {
    graph: &'b PointGraph,
    record: &'b BodyRecord<'w>,
}

impl<'b, 'w> OutlivedValues<'b, 'w> {
    pub fn new(graph: &'b PointGraph, record: &'b BodyRecord<'w>) -> Self {
        Self { graph, record }
    }

    pub fn arm_binders(&self) -> &'b [OutlivedBinder<'w>] {
        &self.record.scopes.outlived_binders
    }

    pub fn loans(&self) -> Vec<OutlivedLoan<'b>> {
        let outlived = self.outlived_loans();
        (self.record.scopes.endings.iter())
            .flat_map(|ending| outlived.at(ending))
            .collect()
    }

    pub fn drop_a_lender(&self) -> bool {
        let outlived = self.outlived_loans();
        (self.record.scopes.endings.iter()).any(|ending| outlived.end_a_lender_at(ending))
    }

    fn outlived_loans(&self) -> OutlivedLoans<'b> {
        OutlivedLoans::new(self.graph, &self.record.loans, &self.record.regions)
    }
}
