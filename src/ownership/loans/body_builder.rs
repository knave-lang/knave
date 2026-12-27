use super::body_facts::BodyFacts;
use super::body_flow::BodyFlow;
use super::closure::Closure;
use super::closure_holders::ClosureHolders;
use super::holdings::Holdings;
use super::lender::Lender;
use super::local_scopes::LocalScopes;
use super::loop_heads::LoopHeads;
use super::loop_scope::LoopScope;
use super::open_locals::OpenLocals;
use super::operand_evaluation::OperandEvaluation;
use super::point_id::PointId;

#[derive(Default)]
pub struct BodyBuilder<'w> {
    flow: BodyFlow,
    loops: LoopHeads<'w>,
    closures: ClosureHolders,
    open_locals: OpenLocals,
}

impl<'w> BodyBuilder<'w> {
    pub fn join(&mut self, before: &[PointId]) -> PointId {
        self.flow.graph.join(before)
    }

    pub fn lender(&mut self, point: PointId) -> Lender<'_> {
        Lender::new(&mut self.flow, self.closures.copied(), point)
    }

    pub fn operands(&mut self) -> OperandEvaluation<'_> {
        OperandEvaluation::new(&mut self.flow)
    }

    pub fn scopes(&mut self) -> LocalScopes<'_> {
        LocalScopes::new(&mut self.flow, &mut self.open_locals)
    }

    pub fn loops(&mut self) -> LoopScope<'_, 'w> {
        LoopScope::new(&mut self.flow.graph, &mut self.loops)
    }

    pub fn closures(&mut self) -> &mut ClosureHolders {
        &mut self.closures
    }

    pub fn into_facts(mut self, returned: Holdings, closures: Vec<Closure<'w>>) -> BodyFacts<'w> {
        let opaque_results = std::mem::take(self.closures.results());
        let BodyFlow {
            graph,
            loans,
            regions,
        } = self.flow;
        BodyFacts::new(graph, loans, regions.into_regions())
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
