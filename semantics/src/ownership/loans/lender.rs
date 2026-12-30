use super::access::{Borrowing, Copying, Move};
use super::awaiting::AwaitedLoans;
use super::control_flow_graph::ControlFlowGraph;
use super::holdings::Holdings;
use super::lending::Lending;
use super::loan_place::LoanPlace;
use super::loan_table::LoanTable;
use super::place_access::PlaceAccess;
use super::point_id::PointId;
use super::waiting::CallWait;
use crate::ownership::loan_slots::Slot;
use crate::source::Span;

pub struct Lender<'l> {
    graph: &'l mut ControlFlowGraph,
    loans: &'l mut LoanTable,
    awaited: &'l mut AwaitedLoans,
    point: PointId,
}

impl<'l> Lender<'l> {
    pub fn new(
        graph: &'l mut ControlFlowGraph,
        (loans, awaited): (&'l mut LoanTable, &'l mut AwaitedLoans),
        point: PointId,
    ) -> Self {
        Self {
            graph,
            loans,
            awaited,
            point,
        }
    }

    pub fn lend(&mut self, lending: Lending) -> Holdings {
        let access = lending.access();
        let loan = self.loans.record(lending, self.point);
        self.access(access.lending(loan));
        Holdings::from(loan)
    }

    pub fn record(&mut self, (slot, lending): (Slot, Lending)) -> Holdings {
        Holdings::from((slot, self.loans.record_captured(lending, self.point)))
    }

    pub fn read(&mut self, place: LoanPlace, span: Span) {
        self.access(PlaceAccess::new(place, &Borrowing, span));
    }

    pub fn copy(&mut self, place: LoanPlace, span: Span) {
        self.access(PlaceAccess::new(place, &Copying, span));
    }

    pub fn move_out(&mut self, place: LoanPlace, span: Span) {
        self.access(PlaceAccess::new(place, &Move, span));
    }

    fn access(&mut self, access: PlaceAccess) {
        self.graph.access(self.point, access);
    }

    pub fn receive(&mut self, passed: &Holdings, wait: CallWait, span: Span) {
        for (_, loan) in passed.known().loans() {
            self.loans.loan_mut(loan).life_mut().pass_over(wait);
        }
        for value in passed.known().values() {
            self.graph.using(wait.called_at, value.binding(), span);
        }
        self.awaited.wait(wait, passed);
    }
}
