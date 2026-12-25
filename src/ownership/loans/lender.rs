use super::access::{Access, Copying, Move};
use super::control_flow_graph::ControlFlowGraph;
use super::holdings::Holdings;
use super::lending::Lending;
use super::loan_place::LoanPlace;
use super::loan_table::LoanTable;
use super::place_access::PlaceAccess;
use super::point_id::PointId;
use super::scoped_regions::ScopedRegions;
use crate::source::Span;

pub struct Lender<'l> {
    graph: &'l mut ControlFlowGraph,
    loans: &'l mut LoanTable,
    regions: &'l ScopedRegions,
    point: PointId,
}

impl<'l> Lender<'l> {
    pub fn new(
        graph: &'l mut ControlFlowGraph,
        loans: &'l mut LoanTable,
        regions: &'l ScopedRegions,
    ) -> Self {
        Self {
            graph,
            loans,
            regions,
            point: PointId::ENTRY,
        }
    }

    pub fn at(self, point: PointId) -> Self {
        Self { point, ..self }
    }

    pub fn lend(&mut self, lending: Lending) -> Holdings {
        let access = lending.access();
        let loan = self.loans.record(lending, self.point);
        self.access(access.lending(loan));
        Holdings::from(loan)
    }

    pub fn move_out(&mut self, place: LoanPlace, span: Span) {
        if place.is_whole() && !self.is_copied(&place) {
            self.graph.values().release(self.point, place.root());
        }
        self.move_part_out(place, span);
    }

    pub fn move_part_out(&mut self, place: LoanPlace, span: Span) {
        let moving: &'static dyn Access = if self.is_copied(&place) {
            &Copying
        } else {
            &Move
        };
        self.access(PlaceAccess::new(place, moving, span));
    }

    fn is_copied(&mut self, place: &LoanPlace) -> bool {
        self.graph.values().closures().are_copied_from(place.root())
    }

    pub fn access(&mut self, access: PlaceAccess) {
        self.graph.access(self.point, access);
    }

    pub fn receive(&mut self, passed: &Holdings, span: Span) {
        let point = self.point;
        self.graph
            .receive(point, passed.loans().map(|(_, loan)| loan));
        for value in passed.values() {
            if self.regions.has_ended(value.binding()) {
                let loans = self.regions.loans_of(&Holdings::from(value));
                self.graph.receive(point, loans);
            } else {
                self.graph.values().using(point, value.binding(), span);
            }
        }
    }
}
