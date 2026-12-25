use std::collections::BTreeSet;

use super::holdings::Holdings;
use super::loan_id::LoanId;
use super::loan_table::LoanTable;
use super::point_graph::PointGraph;
use super::stores::Stores;
use super::value_flow::ValueFlow;
use super::value_regions::ValueRegions;
use super::value_write::ValueWrite;
use crate::core::BindingId;

pub struct FollowedFlow<'b> {
    flow: &'b ValueFlow,
    replaced: BTreeSet<LoanId>,
    stores: Vec<ValueWrite>,
    regions: ValueRegions,
}

impl<'b> FollowedFlow<'b> {
    pub fn after_a_replacement(
        flow: &'b ValueFlow,
        graph: &PointGraph,
        loans: &LoanTable,
    ) -> Option<Self> {
        let replaced = flow.loans_of_replaced_values();
        if replaced.is_empty() {
            return None;
        }
        let regions = flow.regions();
        let stores = Stores {
            graph,
            loans,
            regions,
        }
        .writes();
        Some(Self {
            replaced,
            regions: Self::regions_after(flow, &stores),
            stores,
            flow,
        })
    }

    fn regions_after(flow: &ValueFlow, stores: &[ValueWrite]) -> ValueRegions {
        let mut after = flow.regions().clone();
        for write in flow.writes().iter().chain(stores) {
            after.flow_into(write.binding, &write.held);
        }
        after.resolved()
    }

    pub fn replaced_loans(&self) -> impl Iterator<Item = LoanId> + '_ {
        self.replaced.iter().copied()
    }

    pub fn writes(&self) -> impl Iterator<Item = &ValueWrite> {
        self.flow.writes().iter().chain(&self.stores)
    }

    pub fn written_values(&self) -> BTreeSet<BindingId> {
        self.writes().map(|write| write.binding).collect()
    }

    pub fn loans_held_by(&self, held: &Holdings) -> BTreeSet<LoanId> {
        self.regions.of_holdings(held)
    }
}
