use super::body_exits::BodyExits;
use super::body_facts::BodyFacts;
use super::closure::Closure;
use super::control_flow_graph::ControlFlowGraph;
use super::drop_scopes::{DropScopes, LeftScopes};
use super::holdings::Holdings;
use super::lender::Lender;
use super::loan_table::LoanTable;
use super::loop_heads::LoopHeads;
use super::loop_scope::LoopScope;
use super::point_id::PointId;
use super::value_regions::ValueRegions;
use super::value_use::ValueUse;
use super::value_write::ValueWrite;
use super::walked_body::WalkedBody;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::TypedBinder;

#[derive(Default)]
pub struct BodyBuilder<'w> {
    graph: ControlFlowGraph,
    loans: LoanTable,
    regions: ValueRegions,
    loops: LoopHeads<'w>,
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

    pub fn read(&mut self, at: PointId, binding: BindingId, span: Span) -> PointId {
        let point = self.graph.join(&[at]);
        self.graph.using(point, ValueUse::named(binding, span));
        point
    }

    pub fn define(&mut self, point: PointId, binder: &TypedBinder, held: &Holdings) {
        let write = ValueWrite::bound(binder.binding, held.clone());
        self.graph.write(point, write);
        self.regions.flow_into(binder.binding, held);
    }

    pub fn lender(&mut self, point: PointId) -> Lender<'_> {
        Lender::new(&mut self.graph, &mut self.loans, point)
    }

    pub fn loops(&mut self) -> LoopScope<'_, 'w> {
        LoopScope::new(&mut self.graph, &mut self.loops)
    }

    pub fn scopes(&mut self) -> &mut DropScopes<'w> {
        &mut self.scopes
    }

    pub fn into_facts(self, returned: Holdings, closures: Vec<Closure<'w>>) -> BodyFacts<'w> {
        let LeftScopes { endings, arms } = self.scopes.into();
        BodyFacts::from(WalkedBody {
            graph: self.graph.finished(),
            loans: self.loans,
            regions: self.regions,
            exits: BodyExits { returned, arms },
            closures,
            endings,
        })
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
