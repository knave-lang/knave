use crate::core::TemplateEnd;
use crate::ownership::loans::drops::DropPlace;
use crate::ownership::loans::expression_walk::ExpressionWalk;
use crate::ownership::loans::point_id::PointId;
use crate::ownership::loans::walked::Walked;
use crate::source::Span;
use crate::types::TypedExpr;

pub struct PathEnds<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
}

impl<'c, 'w> PathEnds<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { walk }
    }

    pub fn after(self, expr: &TypedExpr, walked: Walked) -> Walked {
        match self.walk.rules().types().template_ends.after(expr) {
            TemplateEnd::GoesOn => walked,
            TemplateEnd::Unknown => {
                self.walk.builder().exits().drops.doubts.doubt_the_path();
                walked
            }
            TemplateEnd::Stops => self.stopped(walked.end, expr.span),
        }
    }

    pub fn enter_branch(self) {
        self.walk.builder().exits().drops.doubts.enter();
    }

    pub fn leave_branch(self, walked: Walked) -> Walked {
        let doubts = &mut self.walk.builder().exits().drops.doubts;
        let is_in_doubt = doubts.cover_the_branch();
        doubts.leave_branch();
        if is_in_doubt {
            Walked::holding(self.doubted(walked.end), walked.held)
        } else {
            walked
        }
    }

    pub fn before_repeating(self, again: PointId) -> PointId {
        if (self.walk.builder().exits().drops.doubts).cover_the_path() {
            self.doubted(again)
        } else {
            again
        }
    }

    pub fn repeated(self, again: PointId, recur: Span) -> Walked {
        let drops = &mut self.walk.builder().exits().drops;
        drops.repeat_the_loop(DropPlace::Recur(recur), again);
        self.nowhere()
    }

    fn doubted(self, at: PointId) -> PointId {
        let doubted = self.walk.builder().join(&[at]);
        self.walk.builder().exits().drops.events.doubt(doubted);
        doubted
    }

    fn stopped(self, at: PointId, template: Span) -> Walked {
        let stop = self.walk.builder().join(&[at]);
        let drops = &mut self.walk.builder().exits().drops;
        drops.stop(DropPlace::Stop(template), stop);
        self.nowhere()
    }

    fn nowhere(self) -> Walked {
        Walked::at(self.walk.builder().join(&[]))
    }
}
