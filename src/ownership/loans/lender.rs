use super::access::{Borrowing, Move};
use super::control_flow_graph::ControlFlowGraph;
use super::holdings::Holdings;
use super::lending::Lending;
use super::loan_place::LoanPlace;
use super::loan_table::LoanTable;
use super::place_access::PlaceAccess;
use super::point_id::PointId;
use super::receipts::Receipts;
use super::temporary::Temporary;
use crate::source::Span;
use crate::types::TypedExpr;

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

    pub fn read(&mut self, place: LoanPlace, span: Span) {
        self.access(PlaceAccess::new(place, &Borrowing, span));
    }

    pub fn move_out(&mut self, place: LoanPlace, span: Span) {
        self.access(PlaceAccess::new(place, &Move, span));
    }

    pub fn lend_temporary(&mut self, value: &TypedExpr, held: &Holdings) {
        let temporary = Temporary::holding(held, &value.ty, self.point);
        self.loans.receipts_mut().add_temporary(temporary);
    }

    pub fn receipts(self) -> &'l mut Receipts {
        self.loans.receipts_mut()
    }

    fn access(&mut self, access: PlaceAccess) {
        self.graph.access(self.point, access);
    }

    pub fn receive(&mut self, passed: &Holdings, span: Span) {
        let point = self.point;
        self.graph
            .receive(point, passed.loans().map(|(_, loan)| loan));
        for value in passed.values() {
            self.graph.using(point, value.binding(), span);
        }
    }
}
