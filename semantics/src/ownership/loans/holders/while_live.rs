use super::holding_rule::{HoldingRule, LoanHolders};
use super::replaced_locals::ReplacedLocals;
use crate::ownership::loans::body_record::BodyRecord;
use crate::ownership::loans::holders_by_loan::HoldersByLoan;
use crate::ownership::loans::live_values::LiveValues;
use crate::ownership::loans::loan_holder::LoanHolder;
use crate::ownership::loans::loan_id::LoanId;
use crate::ownership::loans::point_facts::PointFacts;
use crate::ownership::loans::point_graph::PointGraph;
use crate::ownership::loans::result_loans::ResultLoans;

pub struct WhileLive;

struct LiveHolders {
    values: LiveValues,
    result: ResultLoans,
    holders: HoldersByLoan,
}

impl HoldingRule for WhileLive {
    fn graph(&self, graph: PointGraph, _: ReplacedLocals) -> PointGraph {
        graph
    }

    fn holders<'b>(
        &self,
        graph: &'b PointGraph,
        record: &'b BodyRecord<'_>,
    ) -> Box<dyn LoanHolders + 'b> {
        let returned = record.regions.of_holdings(&record.returned);
        let restored = record.restored.iter().copied();
        let holders = HoldersByLoan::of(record.regions.held().chain(restored));
        Box::new(LiveHolders {
            values: LiveValues::of(graph, holders.holding_values()),
            result: ResultLoans::of(graph, &record.loans, &returned),
            holders,
        })
    }
}

impl LoanHolders for LiveHolders {
    fn holder_at(&self, facts: &PointFacts<'_>, loan: LoanId) -> Option<LoanHolder> {
        let point = facts.point();
        self.holders
            .holders(loan)
            .find(|value| self.values.holds_before(point, *value))
            .map(LoanHolder::Value)
            .or_else(|| facts.received().contains(&loan).then_some(LoanHolder::Call))
            .or_else(|| {
                self.result
                    .holds_at(loan, point)
                    .then_some(LoanHolder::Result)
            })
    }
}
