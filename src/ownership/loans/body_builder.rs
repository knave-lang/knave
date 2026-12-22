use super::body_facts::BodyFacts;
use super::body_record::BodyRecord;
use super::closure::Closure;
use super::control_flow_graph::ControlFlowGraph;
use super::holdings::Holdings;
use super::lender::Lender;
use super::loan_table::LoanTable;
use super::loop_heads::LoopHeads;
use super::loop_scope::LoopScope;
use super::outlived_loans::OutlivedLoans;
use super::point_id::PointId;
use super::temporary_scope::TemporaryScope;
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
    outlived: OutlivedLoans,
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
        self.regions.flow_into(binder.binding, held);
    }

    pub fn lender(&mut self, point: PointId) -> Lender<'_> {
        Lender::new(&mut self.graph, &mut self.loans, point)
    }

    pub fn loops(&mut self) -> LoopScope<'_, 'w> {
        LoopScope::new(&mut self.graph, &mut self.loops)
    }

    pub fn temporaries(&mut self) -> TemporaryScope<'_> {
        TemporaryScope::new(&mut self.graph, &self.loans, &mut self.outlived)
    }

    pub fn into_facts(mut self, returned: Holdings, closures: Vec<Closure<'w>>) -> BodyFacts<'w> {
        self.flow_stored_temporaries();
        BodyFacts::new(BodyRecord {
            graph: self.graph.finished(),
            loans: self.loans,
            regions: self.regions.resolved(),
            returned,
            closures,
            outlived: self.outlived,
        })
    }

    fn flow_stored_temporaries(&mut self) {
        for stored in &self.outlived.stored {
            let temporaries = self.loans.temporaries_in(&stored.held);
            self.regions.flow_into(stored.target, &temporaries);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::BodyBuilder;
    use crate::ownership::loans::loop_heads::LoopHead;
    use crate::ownership::loans::point_id::PointId;

    #[test]
    fn a_loop_is_the_innermost_from_its_entry_until_it_is_left() {
        let mut builder = BodyBuilder::default();
        let head = builder.join(&[PointId::ENTRY]);
        assert!(builder.loops().innermost().is_none());
        let turn = builder.temporaries().start();
        builder.loops().enter(LoopHead {
            point: head,
            parameters: &[],
            turn,
        });
        let innermost = builder.loops().innermost();
        assert!(innermost.is_some_and(|innermost| innermost.point == head));
        builder.loops().leave();
        assert!(builder.loops().innermost().is_none());
    }
}
