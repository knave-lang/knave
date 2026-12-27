use super::access::{Access, CopiedRead};
use super::control_flow_graph::ControlFlowGraph;
use super::holdings::Holdings;
use super::lending::Lending;
use super::loan_table::LoanTable;
use super::moved_part::MovedPart;
use super::moving::Moving;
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

    pub fn move_out(&mut self, moved: MovedPart) {
        if moved.place.path().is_whole() {
            self.graph.values().release(self.point, moved.place.root());
        }
        self.move_part_out(moved);
    }

    pub fn move_part_out(&mut self, moved: MovedPart) {
        let moving: &'static dyn Access = if self.is_copied(&moved) {
            &CopiedRead
        } else {
            moved.access
        };
        self.access(PlaceAccess::new(moved.place, moving, moved.span));
    }

    fn is_copied(&mut self, moved: &MovedPart) -> bool {
        moved.moving == Moving::WithItsClosures
            && (self.graph.values().closures().copied()).contain(moved.place.root())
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
