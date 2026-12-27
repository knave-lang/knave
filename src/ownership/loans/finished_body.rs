use super::closure::Closure;
use super::control_flow_graph::ControlFlowGraph;
use super::holdings::Holdings;
use super::loan_id::LoanId;
use super::loan_table::LoanTable;
use super::losses::Losses;
use super::lost_slots::LostSlots;
use super::value_regions::ValueRegions;
use crate::core::BindingId;

pub struct FinishedBody<'w> {
    pub graph: ControlFlowGraph,
    pub loans: LoanTable,
    pub regions: ValueRegions,
    pub losses: Losses,
    pub restored: Vec<(BindingId, LoanId)>,
    pub returned: Holdings,
    pub closures: Vec<Closure<'w>>,
}

impl FinishedBody<'_> {
    pub fn lenders_of(&self, held: &Holdings) -> impl Iterator<Item = BindingId> + '_ {
        (self.regions.of_holdings(held).into_iter()).map(|loan| self.loans.lender_of(loan))
    }

    pub fn may_lose_a_loan(&self) -> bool {
        let lost: &LostSlots = self.returned.as_ref();
        !(lost.is_empty()
            && self.losses.defined.is_empty()
            && self.losses.stored_into.is_empty()
            && self.losses.received.is_empty())
    }
}
