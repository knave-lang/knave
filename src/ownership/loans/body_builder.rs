use super::body_facts::BodyFacts;
use super::closure::Closure;
use super::closure_holders::ClosureHolders;
use super::control_flow_graph::ControlFlowGraph;
use super::evaluation::Evaluation;
use super::holdings::Holdings;
use super::lender::Lender;
use super::loan_table::LoanTable;
use super::loop_heads::LoopHeads;
use super::loop_scope::LoopScope;
use super::point_id::PointId;
use super::scoped_regions::ScopedRegions;
use crate::types::TypedBinder;

#[derive(Default)]
pub struct BodyBuilder<'w> {
    graph: ControlFlowGraph,
    loans: LoanTable,
    regions: ScopedRegions,
    loops: LoopHeads<'w>,
}

impl<'w> BodyBuilder<'w> {
    pub fn join(&mut self, before: &[PointId]) -> PointId {
        self.graph.join(before)
    }

    pub fn define(&mut self, point: PointId, binder: &TypedBinder, held: &Holdings) {
        self.graph.values().define(point, binder.binding);
        self.regions.flow_into(binder.binding, held);
    }

    pub fn lender(&mut self, point: PointId) -> Lender<'_> {
        Lender::new(&mut self.graph, &mut self.loans, &self.regions).at(point)
    }

    pub fn evaluation(&mut self) -> Evaluation<'_> {
        Evaluation::new(&mut self.graph, &mut self.regions, &self.loans)
    }

    pub fn loops(&mut self) -> LoopScope<'_, 'w> {
        LoopScope::new(&mut self.graph, &mut self.loops)
    }

    pub fn closures(&mut self) -> &mut ClosureHolders {
        self.graph.values().closures()
    }

    pub fn into_facts(mut self, returned: Holdings, closures: Vec<Closure<'w>>) -> BodyFacts<'w> {
        let opaque_results = std::mem::take(self.closures().results());
        BodyFacts::new(
            self.graph.finished(),
            self.loans,
            self.regions.into_regions(),
        )
        .returning(returned)
        .with_closures(closures, opaque_results)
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
