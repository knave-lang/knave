use rustc_hash::FxHashSet;

use super::access::{Borrowing, Move};
use super::control_flow_graph::ControlFlowGraph;
use super::holdings::{ComputingClosure, Holdings};
use super::lending::Lending;
use super::lent_temporary_value::LentTemporaryValue;
use super::loan_id::LoanId;
use super::loan_place::LoanPlace;
use super::loan_table::LoanTable;
use super::place_access::PlaceAccess;
use super::point_id::PointId;
use crate::core::BindingId;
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

    pub fn lend_temporary(&mut self, temporary: LentTemporaryValue) -> Holdings {
        Holdings::from(self.loans.record_temporary(temporary, self.point))
    }

    pub fn only_computing(&self, held: Holdings, item_sources: &FxHashSet<BindingId>) -> Holdings {
        let lends_an_item = |loan: &LoanId| {
            (self.loans.loan(*loan).lending())
                .is_none_or(|lending| item_sources.contains(&lending.lent().root()))
        };
        let computing_loans = (held.loans())
            .map(|(_, loan)| loan)
            .filter(|loan| !lends_an_item(loan))
            .collect();
        Holdings::from(ComputingClosure {
            held,
            computing_loans,
            item_sources,
        })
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

    pub fn receive(&mut self, passed: &Holdings, span: Span) {
        let point = self.point;
        self.graph
            .receive(point, passed.loans().map(|(_, loan)| loan));
        for value in passed.values() {
            self.graph.using(point, value.binding(), span);
        }
    }
}
