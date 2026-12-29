use super::access::{Access, CopiedRead};
use super::body_flow::BodyFlow;
use super::copied_closures::CopiedClosures;
use super::held_value::HeldRole;
use super::holdings::Holdings;
use super::lending::Lending;
use super::moved_part::MovedPart;
use super::moving::Moving;
use super::place_access::PlaceAccess;
use super::point_id::PointId;
use super::received_loan::ReceivedLoan;
use crate::source::Span;

pub struct Lender<'l> {
    flow: &'l mut BodyFlow,
    copied: &'l CopiedClosures<'l>,
    point: PointId,
}

impl<'l> Lender<'l> {
    pub fn new(flow: &'l mut BodyFlow, copied: &'l CopiedClosures<'l>, point: PointId) -> Self {
        Self {
            flow,
            copied,
            point,
        }
    }

    pub fn lend(&mut self, lending: Lending) -> Holdings {
        let access = lending.access();
        let loan = self.flow.loans.record(lending, self.point);
        self.access(access.lending(loan));
        Holdings::from(loan)
    }

    pub fn move_out(&mut self, moved: MovedPart) {
        if moved.place.path().is_whole() {
            self.flow
                .graph
                .values()
                .release(self.point, moved.place.root());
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

    fn is_copied(&self, moved: &MovedPart) -> bool {
        moved.moving == Moving::WithItsClosures && self.copied.contain(moved.place.root())
    }

    pub fn access(&mut self, access: PlaceAccess) {
        self.flow.graph.access(self.point, access);
    }

    pub fn receive(&mut self, passed: &Holdings, span: Span) {
        let point = self.point;
        self.flow.graph.receive(
            point,
            passed.loans().map(|(_, loan)| ReceivedLoan::Used(loan)),
        );
        for value in passed.values() {
            if self.flow.regions.has_ended(value.binding()) {
                let loans = self.flow.regions.loans_of(&Holdings::from(value));
                self.flow
                    .graph
                    .receive(point, loans.into_iter().map(ReceivedLoan::Used));
            } else if value.role() == HeldRole::Enclosed {
                (self.flow.graph.values()).using_enclosed(point, value.binding(), span);
            } else {
                self.flow.graph.values().using(point, value.binding(), span);
            }
        }
    }
}
