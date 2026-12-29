use super::control_flow_graph::ControlFlowGraph;
use super::holdings::Holdings;
use super::lending::Lending;
use super::loan_id::LoanId;
use super::loan_table::LoanTable;
use super::place_access::PlaceAccess;
use super::point_id::PointId;
use super::value_use::ValueUse;
use super::value_write::ValueWrite;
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

    pub fn lend_temporary(&mut self) -> LoanId {
        self.loans.record_temporary()
    }

    pub fn write(&mut self, write: ValueWrite) {
        self.graph.write(self.point, write);
    }

    pub fn access(&mut self, access: PlaceAccess) {
        self.graph.access(self.point, access);
    }

    pub fn receive(&mut self, passed: &Holdings, span: Span) {
        let point = self.point;
        self.graph
            .receive(point, passed.loans().map(|(_, loan)| loan));
        for value in passed.known().values() {
            (self.graph).using(point, ValueUse::passed_on(value.binding(), span));
        }
    }
}
