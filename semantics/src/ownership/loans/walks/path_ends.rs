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
        let ends = &self.walk.rules().types().template_ends;
        if ends.stop_after(expr) {
            self.stopped(walked.end, expr.span)
        } else {
            walked
        }
    }

    pub fn after_branch(self, branch: &TypedExpr, walked: Walked) -> Walked {
        let types = self.walk.rules().types();
        if !types.destructor_reads.can_happen()
            || types.template_ends.after_the_last_of(branch) != TemplateEnd::Unknown
        {
            return walked;
        }
        let end = self.walk.builder().join(&[walked.end]);
        self.walk.builder().exits().drops.events.doubt(end);
        Walked::holding(end, walked.held)
    }

    pub fn repeated(self, again: PointId, recur: Span) -> Walked {
        let drops = &mut self.walk.builder().exits().drops;
        drops.repeat_the_loop(DropPlace::Recur(recur), again);
        self.nowhere()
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
