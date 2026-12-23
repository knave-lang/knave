use super::access::{Borrowing, Move};
use super::control_flow_graph::ControlFlowGraph;
use super::holdings::Holdings;
use super::lending::Lending;
use super::loan_depth::LoanDepth;
use super::loan_place::LoanPlace;
use super::loan_table::LoanTable;
use super::passed_holdings::PassedHoldings;
use super::place_access::PlaceAccess;
use super::point_id::PointId;
use super::probed_value::{ProbedLayer, ProbedValue};
use crate::source::Span;
use crate::types::TypedExpr;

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
        let loan = self.loans.record(lending, self.point);
        self.access(access.lending(loan));
        Holdings::from(loan)
    }

    pub fn hold(&mut self, lending: Lending) -> Holdings {
        Holdings::from(self.loans.record(lending, self.point))
    }

    pub fn lend_temporary(&mut self, value: &'w TypedExpr) -> Holdings {
        Holdings::from(self.loans.record_temporary(value))
    }

    pub fn lend_probes(&mut self, value: ProbedValue) -> Holdings {
        (0..LoanDepth::LAYERS)
            .map(|index| {
                let depth = LoanDepth::at(index);
                let probe = self.loans.record_probe(ProbedLayer { value, depth });
                (0..index).fold(Holdings::from(probe), |held, _| held.within())
            })
            .fold(Holdings::default(), Holdings::merged)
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
}
