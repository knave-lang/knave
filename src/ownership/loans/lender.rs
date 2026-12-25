use super::access::{Borrowing, Move};
use super::control_flow_graph::ControlFlowGraph;
use super::held_loan::HeldLoan;
use super::held_value::{HeldRole, HeldValue};
use super::holdings::{Holdings, MovedParts};
use super::lending::Lending;
use super::lent_temporary_value::LentTemporaryValue;
use super::loan_place::LoanPlace;
use super::loan_table::LoanTable;
use super::part_moves::PartMoves;
use super::place_access::PlaceAccess;
use super::point_id::PointId;
use super::root_moves::RootMoves;
use super::value_use::ValueUse;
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

    pub fn moved_by_root(&self, held: &Holdings, moves: &dyn RootMoves) -> Holdings {
        let moves_of_a_loan = |held: HeldLoan| {
            (self.loans.loan(held.loan).lending()).map_or_else(PartMoves::unchanged, |lending| {
                moves.of_a_loan_on(lending.lent().root(), held.hold)
            })
        };
        let moves_of_a_value = |value: HeldValue| match value.role() {
            HeldRole::Value => moves.of_a_value(value.binding()),
            HeldRole::CallResult => PartMoves::unchanged(),
        };
        Holdings::from(MovedParts {
            held,
            loans: &moves_of_a_loan,
            values: &moves_of_a_value,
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
            .receive(point, passed.loans().map(|held| held.loan));
        for value in passed.values() {
            let used = ValueUse {
                binding: value.binding(),
                taken: value.placement().into(),
                span,
            };
            self.graph.using(point, used);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ControlFlowGraph, HeldRole, Holdings, Lender, LoanTable, PointId};
    use crate::core::BindingId;
    use crate::ownership::loans::item_roots::ItemRoots;

    #[test]
    fn what_a_called_closure_returned_stays_where_it_is_in_the_items() {
        let mut graph = ControlFlowGraph::default();
        let mut loans = LoanTable::default();
        let lender = Lender::new(&mut graph, &mut loans, PointId::ENTRY);
        let held = Holdings::from(HeldRole::CallResult.of(BindingId::from_index(1)));
        let made = lender.moved_by_root(&held, &ItemRoots::default());
        assert_eq!(made, held);
    }
}
