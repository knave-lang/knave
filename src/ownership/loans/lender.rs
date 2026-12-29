use super::access::{Borrowing, Move};
use super::control_flow_graph::ControlFlowGraph;
use super::holdings::Holdings;
use super::kept_loans::KeptLoans;
use super::lending::Lending;
use super::loan_place::LoanPlace;
use super::loan_table::LoanTable;
use super::place_access::PlaceAccess;
use super::point_id::PointId;
use crate::core::BindingId;
use crate::ownership::loan_slots::Slot;
use crate::source::Span;

pub struct Lender<'l> {
    graph: &'l mut ControlFlowGraph,
    loans: &'l mut LoanTable,
    point: PointId,
}

impl<'l> Lender<'l> {
    pub fn new(graph: &'l mut ControlFlowGraph, loans: &'l mut LoanTable, point: PointId) -> Self {
        Self {
            graph,
            loans,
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

    pub fn move_out(&mut self, place: LoanPlace, span: Span) {
        self.access(PlaceAccess::new(place, &Move, span));
    }

    fn access(&mut self, access: PlaceAccess) {
        self.graph.access(self.point, access);
    }

    pub fn kept(&mut self) -> &mut KeptLoans {
        self.loans.kept_mut()
    }

    pub fn leave_out(&mut self, absent: impl Iterator<Item = BindingId>) {
        for binding in absent {
            self.graph.define(self.point, binding);
        }
    }

    pub fn receive(&mut self, passed: &Holdings, span: Span) {
        let point = self.point;
        self.graph
            .receive(point, passed.loans().map(|(_, loan)| loan));
        for value in passed.known().values() {
            self.graph.using(point, value.binding(), span);
        }
    }
}
