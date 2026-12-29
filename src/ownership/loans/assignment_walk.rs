use super::call_site::CallSite;
use super::call_walk::CallWalk;
use super::expression_walk::ExpressionWalk;
use super::fill::Fill;
use super::holdings::Holdings;
use super::loan_place::LoanPlace;
use super::point_id::PointId;
use super::value_events::ValueEvent;
use super::walked::Walked;
use crate::types::{PassedCall, TypedAssignment};

pub struct AssignmentWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
    assignment: &'w TypedAssignment,
}

impl<'c, 'w> AssignmentWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>, assignment: &'w TypedAssignment) -> Self {
        Self { walk, assignment }
    }

    pub fn walk(mut self, at: PointId) -> Walked {
        let site = CallSite::new(PassedCall {
            callee: &self.assignment.template,
            arguments: &self.assignment.arguments,
        });
        let (called, passed) = CallWalk::new(self.walk, site).passed(at);
        let Some(place) = LoanPlace::of(&self.assignment.place().value) else {
            return Walked::at(called.end);
        };
        let written = passed[self.assignment.value_position()]
            .received()
            .into_owned();
        let end = self.walk.builder().join(&[called.end]);
        self.fill(&place, end, written);
        Walked::at(end)
    }

    fn fill(&mut self, place: &LoanPlace, at: PointId, written: Holdings) {
        let whole = place
            .whole_value()
            .filter(|_| self.assignment.path.is_the_whole_place());
        let fill = match whole {
            Some(value) => {
                self.drop_replaced(place, at);
                Fill::whole(value, at, written)
            }
            None => Fill::part(place.root(), at, written),
        };
        self.walk.builder().exits().drops.events.record_fill(fill);
    }

    fn drop_replaced(&mut self, place: &LoanPlace, at: PointId) {
        let replaced = &self.assignment.place().value.ty;
        if (self.walk.rules().types().destructor_reads).follow_the_drop_of(replaced) {
            let events = &mut self.walk.builder().exits().drops.events;
            events.record(place.root(), ValueEvent::Dropped, at);
        }
    }
}
