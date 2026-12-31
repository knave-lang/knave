use super::body_record::BodyRecord;
use super::control_flow_graph::ControlFlowGraph;
use super::drops::ScopeExits;
use super::finished_body::FinishedBody;
use super::holdings::Holdings;
use super::lender::Lender;
use super::loan_table::LoanTable;
use super::locals::{DefinedLocal, DefinitionKind, LocalValues, OwnedTypes};
use super::loop_heads::LoopHeads;
use super::loop_scope::LoopScope;
use super::losses::Losses;
use super::point_id::PointId;
use super::scope::RestoredLoans;

#[derive(Default)]
pub struct BodyBuilder<'w> {
    graph: ControlFlowGraph,
    loans: LoanTable,
    locals: LocalValues<'w>,
    loops: LoopHeads<'w>,
    losses: Losses<'w>,
    exits: ScopeExits<'w>,
}

impl<'w> BodyBuilder<'w> {
    pub fn join(&mut self, before: &[PointId]) -> PointId {
        self.graph.join(before)
    }

    pub fn define(&mut self, point: PointId, local: DefinedLocal<'w>, held: &Holdings) {
        if local.kind == DefinitionKind::Bound {
            let regions = self.locals.regions_before_replacements();
            (self.exits.drops.replaced).note_flow(local.binding, held, regions);
        }
        self.locals.define(point, local, held);
        self.graph.define(point, local.binding);
    }

    pub fn locals(&mut self) -> &mut LocalValues<'w> {
        &mut self.locals
    }

    pub fn lender(&mut self, point: PointId) -> Lender<'_> {
        let events = &mut self.exits.drops.events;
        Lender::new((&mut self.graph, &mut self.loans, events), point)
    }

    pub fn loops(&mut self) -> LoopScope<'_, 'w> {
        LoopScope::new(&mut self.graph, &mut self.loops, &mut self.exits.drops)
    }

    pub fn losses(&mut self) -> &mut Losses<'w> {
        &mut self.losses
    }

    pub fn exits(&mut self) -> &mut ScopeExits<'w> {
        &mut self.exits
    }
}

impl<'w> From<(BodyBuilder<'w>, &OwnedTypes<'_>)> for FinishedBody<'w> {
    fn from((built, types): (BodyBuilder<'w>, &OwnedTypes<'_>)) -> Self {
        let locals = built.locals.resolved(types);
        let mut losses = built.losses;
        losses.defined = locals.lost;
        let ScopeExits { arms, drops } = built.exits;
        let record = BodyRecord {
            outlived: arms.outlived_binders(&locals.regions, &built.loans),
            loans: built.loans,
            regions: locals.regions,
            definitions: locals.definitions,
            regions_without_replacements: locals.regions_without_replacements,
            unseen_holders: locals.unseen_holders,
            pending: locals.pending,
            restored: RestoredLoans::default(),
            returned: Holdings::default(),
            closures: Vec::new(),
        };
        Self::new(built.graph, (record, drops.into()), losses)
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
