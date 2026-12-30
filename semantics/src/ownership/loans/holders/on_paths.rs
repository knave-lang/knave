use std::cell::RefCell;

use rustc_hash::{FxHashMap, FxHashSet};

use super::given_holdings::GivenHoldings;
use super::holding_rule::{HoldingRule, LoanHolders};
use super::loan_path::{HeldPoint, LoanPath};
use super::replaced_locals::ReplacedLocals;
use crate::core::BindingId;
use crate::ownership::loans::body_record::BodyRecord;
use crate::ownership::loans::holders_by_loan::HoldersByLoan;
use crate::ownership::loans::live_values::LiveValues;
use crate::ownership::loans::loan_holder::LoanHolder;
use crate::ownership::loans::loan_id::LoanId;
use crate::ownership::loans::point_facts::PointFacts;
use crate::ownership::loans::point_graph::PointGraph;
use crate::ownership::loans::value_regions::ValueRegions;

pub struct OnPaths;

struct PathHolders<'b> {
    graph: &'b PointGraph,
    points: Vec<PointFacts<'b>>,
    regions: &'b ValueRegions,
    given: FxHashMap<BindingId, Vec<&'b GivenHoldings>>,
    holders: HoldersByLoan,
    live: LiveValues,
    reached: RefCell<FxHashMap<LoanId, FxHashSet<HeldPoint>>>,
}

impl HoldingRule for OnPaths {
    fn graph(&self, graph: PointGraph, replaced: ReplacedLocals) -> PointGraph {
        graph.replacing(replaced)
    }

    fn holders<'b>(
        &self,
        graph: &'b PointGraph,
        record: &'b BodyRecord<'_>,
    ) -> Box<dyn LoanHolders + 'b> {
        let holders = HoldersByLoan::of(record.regions.held());
        Box::new(PathHolders {
            graph,
            points: graph.points().map(|(_, facts)| facts).collect(),
            regions: &record.regions,
            given: PathHolders::given_to_each_value(&record.given),
            live: LiveValues::of(graph, holders.holding_values()),
            holders,
            reached: RefCell::default(),
        })
    }
}

impl<'b> PathHolders<'b> {
    fn given_to_each_value(
        given: &'b [GivenHoldings],
    ) -> FxHashMap<BindingId, Vec<&'b GivenHoldings>> {
        let mut by_value: FxHashMap<BindingId, Vec<&GivenHoldings>> = FxHashMap::default();
        for holdings in given {
            by_value.entry(holdings.binding).or_default().push(holdings);
        }
        by_value
    }

    fn reaches(&self, loan: LoanId, held: HeldPoint) -> bool {
        let mut reached = self.reached.borrow_mut();
        let body = (self.graph, self.regions);
        let given = || (self.holders.holders(loan)).filter_map(|value| self.given.get(&value));
        let path = || LoanPath::of(loan, given().flatten().copied(), body);
        (reached.entry(loan))
            .or_insert_with(|| path().through(&self.points))
            .contains(&held)
    }
}

impl LoanHolders for PathHolders<'_> {
    fn holder_at(&self, facts: &PointFacts<'_>, loan: LoanId) -> Option<LoanHolder> {
        let point = facts.point();
        let received = || facts.received().contains(&loan).then_some(LoanHolder::Call);
        (self.holders.holders(loan))
            .filter(|value| self.live.holds_before(point, *value))
            .find(|value| self.reaches(loan, (*value, point)))
            .map(LoanHolder::Value)
            .or_else(received)
    }
}
