use super::body_facts::BodyFacts;
use super::closure::Closure;
use super::control_flow_graph::ControlFlowGraph;
use super::holdings::Holdings;
use super::layer_changes::LayerChanges;
use super::lender::Lender;
use super::loan_shapes::LoanShapes;
use super::loan_table::LoanTable;
use super::loop_heads::LoopHeads;
use super::loop_scope::LoopScope;
use super::point_id::PointId;
use super::probed_value::ProbedValue;
use super::value_regions::ValueRegions;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::TypedBinder;

pub struct BodyBuilder<'w> {
    graph: ControlFlowGraph,
    loans: LoanTable<'w>,
    regions: ValueRegions<'w>,
    loops: LoopHeads<'w>,
}

impl<'w> BodyBuilder<'w> {
    pub fn changes(&mut self) -> &mut LayerChanges<'w> {
        self.regions.changes()
    }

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
        self.regions.flow_into(binder.binding, held);
    }

    pub fn probe_captures(&mut self, returned: &Holdings) {
        for captured in self.regions.captured(returned) {
            let probes = self
                .lender(PointId::ENTRY)
                .lend_probes(ProbedValue::Capture(captured));
            self.regions.hold(captured, &probes);
        }
    }

    pub fn lender(&mut self, point: PointId) -> Lender<'_, 'w> {
        Lender::new(&mut self.graph, &mut self.loans, point)
    }

    pub fn loops(&mut self) -> LoopScope<'_, 'w> {
        LoopScope::new(&mut self.graph, &mut self.loops)
    }

    pub fn into_facts(self, returned: Holdings, closures: Vec<Closure<'w>>) -> BodyFacts<'w> {
        BodyFacts::new(self.graph.finished(), self.loans, self.regions)
            .returning(returned, closures)
    }
}

impl<'w> From<&'w LoanShapes<'w>> for BodyBuilder<'w> {
    fn from(shapes: &'w LoanShapes<'w>) -> Self {
        Self {
            graph: ControlFlowGraph::default(),
            loans: LoanTable::default(),
            regions: ValueRegions::new(shapes),
            loops: LoopHeads::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::BodyBuilder;
    use crate::ownership::loans::loan_shapes::LoanShapes;
    use crate::ownership::loans::point_id::PointId;
    use crate::types::TypedSource;

    #[test]
    fn a_loop_is_the_innermost_from_its_entry_until_it_is_left() {
        let program = TypedSource::expand("(defn main () (println 1))").typed();
        let shapes = LoanShapes::new(&program);
        let mut builder = BodyBuilder::from(&shapes);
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
