use super::body_record::BodyRecord;
use super::control_flow_graph::ControlFlowGraph;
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
use super::scopes::drop_scopes::{DropScopes, LeftScopes};
use super::scopes::recorded_scopes::RecordedScopes;
use super::value_write::ValueWrite;

#[derive(Default)]
pub struct BodyBuilder<'w> {
    graph: ControlFlowGraph,
    loans: LoanTable,
    locals: LocalValues<'w>,
    loops: LoopHeads<'w>,
    losses: Losses<'w>,
    scopes: DropScopes<'w>,
}

impl<'w> From<DropScopes<'w>> for BodyBuilder<'w> {
    fn from(scopes: DropScopes<'w>) -> Self {
        Self {
            scopes,
            ..Self::default()
        }
    }
}

impl<'w> BodyBuilder<'w> {
    pub fn join(&mut self, before: &[PointId]) -> PointId {
        self.graph.join(before)
    }

    pub fn define(&mut self, point: PointId, local: DefinedLocal<'w>, held: &Holdings) {
        self.locals.define(point, local, held);
        let bound = match local.kind {
            DefinitionKind::Bound => held.clone(),
            DefinitionKind::Replaced => Holdings::default(),
        };
        (self.graph).write(point, ValueWrite::bound(local.binding, bound));
    }

    pub fn locals(&mut self) -> &mut LocalValues<'w> {
        &mut self.locals
    }

    pub fn lender(&mut self, point: PointId) -> Lender<'_> {
        Lender::new(&mut self.graph, &mut self.loans, point)
    }

    pub fn loops(&mut self) -> LoopScope<'_, 'w> {
        LoopScope::new(&mut self.graph, &mut self.loops)
    }

    pub fn losses(&mut self) -> &mut Losses<'w> {
        &mut self.losses
    }

    pub fn scopes(&mut self) -> &mut DropScopes<'w> {
        &mut self.scopes
    }
}

impl<'w> From<(BodyBuilder<'w>, &OwnedTypes<'_>)> for FinishedBody<'w> {
    fn from((built, types): (BodyBuilder<'w>, &OwnedTypes<'_>)) -> Self {
        let locals = built.locals.resolved(types);
        let mut losses = built.losses;
        losses.defined = locals.lost;
        let LeftScopes { endings, arms } = built.scopes.into();
        let record = BodyRecord {
            scopes: RecordedScopes {
                outlived_binders: (arms.iter())
                    .flat_map(|exit| exit.outlived_binders(&locals.regions, &built.loans))
                    .collect(),
                endings,
            },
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
        Self::new(built.graph, record, losses)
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
