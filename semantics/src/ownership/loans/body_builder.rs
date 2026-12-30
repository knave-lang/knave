use super::body_record::BodyRecord;
use super::control_flow_graph::ControlFlowGraph;
use super::finished_body::FinishedBody;
use super::holdings::Holdings;
use super::lender::Lender;
use super::loan_table::LoanTable;
use super::loop_heads::LoopHeads;
use super::loop_scope::LoopScope;
use super::losses::Losses;
use super::point_id::PointId;
use super::scope_exits::ScopeExits;
use super::value_drops::ValueDrops;
use super::value_regions::ValueRegions;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::TypedBinder;

#[derive(Default)]
pub struct BodyBuilder<'w> {
    graph: ControlFlowGraph,
    loans: LoanTable,
    regions: ValueRegions,
    loops: LoopHeads<'w>,
    losses: Losses<'w>,
    exits: ScopeExits<'w>,
}

impl<'w> BodyBuilder<'w> {
    pub fn join(&mut self, before: &[PointId]) -> PointId {
        self.graph.join(before)
    }

    pub fn read(&mut self, at: PointId, binding: BindingId, span: Span) -> PointId {
        let point = self.graph.join(&[at]);
        self.graph.using(point, binding, span);
        point
    }

    pub fn define(&mut self, point: PointId, binder: &TypedBinder, held: &Holdings) {
        self.graph.define(point, binder.binding);
        (self.exits.drops.replaced).note_flow(binder.binding, held, &self.regions);
        self.regions.flow_into(binder.binding, held);
        let lost = held.lost();
        if !lost.is_empty() {
            (self.losses.defined.entry(binder.binding).or_default()).extend(lost);
        }
    }

    pub fn lender(&mut self, point: PointId) -> Lender<'_> {
        let events = &mut self.exits.drops.events;
        Lender::new((&mut self.graph, &mut self.loans, events), point)
    }

    pub fn loops(&mut self) -> LoopScope<'_, 'w> {
        LoopScope::new(&mut self.graph, &mut self.loops, &mut self.exits.drops.open)
    }

    pub fn losses(&mut self) -> &mut Losses<'w> {
        &mut self.losses
    }

    pub fn exits(&mut self) -> &mut ScopeExits<'w> {
        &mut self.exits
    }
}

impl<'w> From<BodyBuilder<'w>> for FinishedBody<'w> {
    fn from(built: BodyBuilder<'w>) -> Self {
        let ValueDrops {
            events, replaced, ..
        } = built.exits.drops;
        let regions_at_drops = replaced.regions_at_drops();
        let regions = built.regions.resolved();
        let record = BodyRecord {
            outlived: built.exits.arms.outlived_binders(&regions, &built.loans),
            loans: built.loans,
            regions,
            events,
            regions_at_drops,
            ..BodyRecord::default()
        };
        Self::new(built.graph, record, built.losses)
    }
}

#[cfg(test)]
mod tests {
    use super::BodyBuilder;
    use crate::ownership::loans::point_id::PointId;

    #[test]
    fn a_loop_is_the_innermost_from_its_entry_until_it_is_left() {
        let mut builder = BodyBuilder::default();
        let head = builder.join(&[PointId::ENTRY]);
        assert!(builder.loops().innermost_parameters().is_none());
        builder.loops().enter(head, &[]);
        assert_eq!(
            builder.loops().innermost_parameters().map(<[_]>::len),
            Some(0)
        );
        builder.loops().leave();
        assert!(builder.loops().innermost_parameters().is_none());
    }
}
