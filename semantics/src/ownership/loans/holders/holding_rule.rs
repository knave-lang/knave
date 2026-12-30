use super::replaced_locals::ReplacedLocals;
use crate::ownership::loans::body_record::BodyRecord;
use crate::ownership::loans::loan_holder::LoanHolder;
use crate::ownership::loans::loan_id::LoanId;
use crate::ownership::loans::point_facts::PointFacts;
use crate::ownership::loans::point_graph::PointGraph;

pub trait HoldingRule {
    fn graph(&self, graph: PointGraph, replaced: ReplacedLocals) -> PointGraph;

    fn holders<'b>(
        &self,
        graph: &'b PointGraph,
        record: &'b BodyRecord<'_>,
    ) -> Box<dyn LoanHolders + 'b>;
}

pub trait LoanHolders {
    fn holder_at(&self, facts: &PointFacts<'_>, loan: LoanId) -> Option<LoanHolder>;
}
