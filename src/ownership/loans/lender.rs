use super::access::{Borrowing, Move};
use super::control_flow_graph::ControlFlowGraph;
use super::holdings::Holdings;
use super::lending::Lending;
use super::loan::Loan;
use super::loan_place::LoanPlace;
use super::loan_table::LoanTable;
use super::passed_holdings::PassedHoldings;
use super::place_access::PlaceAccess;
use super::point_id::PointId;
use super::recorded_loan::RecordedLoan;
use crate::core::BindingId;
use crate::source::Span;

pub struct Lender<'l, 'w> {
    graph: &'l mut ControlFlowGraph,
    loans: &'l mut LoanTable<'w>,
    point: PointId,
}

impl<'l, 'w> Lender<'l, 'w> {
    pub fn new(
        graph: &'l mut ControlFlowGraph,
        loans: &'l mut LoanTable<'w>,
        point: PointId,
    ) -> Self {
        Self {
            graph,
            loans,
            point,
        }
    }

    pub fn lend(&mut self, lending: Lending) -> Holdings {
        let access = lending.access();
        let loan = self
            .loans
            .record(RecordedLoan::Place(Loan::new(lending, self.point)));
        self.access(access.lending(loan));
        Holdings::from(loan)
    }

    pub fn hold(&mut self, loan: RecordedLoan<'w>) -> Holdings {
        Holdings::from(self.loans.record(loan))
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

    pub fn receive(&mut self, passed: &PassedHoldings, span: Span) {
        let point = self.point;
        self.graph.receive(point, passed.loans());
        for value in passed.values() {
            self.graph.using(point, value.binding(), span);
        }
    }

    pub fn read_value(&mut self, binding: BindingId, span: Span) {
        self.graph.using(self.point, binding, span);
    }
}
