use super::captured_holders::CapturedHolders;
use super::local_uses::LocalUses;
use super::point_graph::PointGraph;
use super::point_id::PointId;
use super::taking_closure::TakingClosure;
use super::value_use::ValueUse;

pub struct CopiedClosures<'s, 'c, 'w> {
    holders: &'s CapturedHolders<'c, 'w>,
    graph: &'s PointGraph,
}

impl<'s, 'c, 'w> CopiedClosures<'s, 'c, 'w> {
    pub fn new(holders: &'s CapturedHolders<'c, 'w>, graph: &'s PointGraph) -> Self {
        Self { holders, graph }
    }

    pub fn include(&self, taking: &TakingClosure<'_>) -> bool {
        !self.holders.may_be_copied(taking)
            && (self.is_copied_by_a_template(taking) || self.is_used_after_a_hand_over(taking))
    }

    fn is_copied_by_a_template(&self, taking: &TakingClosure<'_>) -> bool {
        taking.hand_overs.is_copied_in_place
            || (taking.hand_overs.copied_locals.iter())
                .any(|local| self.holders.hold(*local, taking))
    }

    fn is_used_after_a_hand_over(&self, taking: &TakingClosure<'_>) -> bool {
        (taking.hand_overs.unreported.iter())
            .filter(|handed| self.holders.hold(handed.binding, taking))
            .any(|handed| match self.point_of(handed) {
                Some(point) => self.is_used_after(point, handed),
                None => true,
            })
    }

    fn point_of(&self, handed: &ValueUse) -> Option<PointId> {
        (self.graph.points())
            .find(|(_, facts)| facts.use_of(handed.binding) == Some(handed.span))
            .map(|(point, _)| point)
    }

    fn is_used_after(&self, point: PointId, handed: &ValueUse) -> bool {
        let after =
            (self.graph).reached_after(point, |later| self.graph.defines(later, handed.binding));
        (after.into_iter())
            .any(|later| LocalUses::of(handed.binding).repeat(handed, &self.graph.facts(later)))
    }
}
