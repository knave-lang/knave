use super::arm_exits::ArmExits;
use super::body_record::BodyRecord;
use super::control_flow_graph::ControlFlowGraph;
use super::finished_body::FinishedBody;
use super::holdings::Holdings;
use super::lender::Lender;
use super::loan_table::LoanTable;
use super::local_values::LocalValues;
use super::loop_heads::LoopHeads;
use super::loop_scope::LoopScope;
use super::losses::Losses;
use super::point_id::PointId;
use crate::core::BindingId;

#[derive(Default)]
pub struct BodyBuilder<'w> {
    graph: ControlFlowGraph,
    loans: LoanTable,
    locals: LocalValues,
    loops: LoopHeads<'w>,
    losses: Losses<'w>,
    arms: ArmExits<'w>,
}

impl<'w> BodyBuilder<'w> {
    pub fn join(&mut self, before: &[PointId]) -> PointId {
        self.graph.join(before)
    }

    pub fn define(&mut self, point: PointId, binding: BindingId, held: &Holdings) {
        self.locals.define(point, binding, held);
        if !self.locals.pending().are_read_from(binding) {
            self.graph.define(point, binding);
        }
    }

    pub fn locals(&mut self) -> &mut LocalValues {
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

    pub fn arms(&mut self) -> &mut ArmExits<'w> {
        &mut self.arms
    }
}

impl<'w> From<BodyBuilder<'w>> for FinishedBody<'w> {
    fn from(built: BodyBuilder<'w>) -> Self {
        let locals = built.locals.resolved();
        let losses = Losses {
            defined: locals.lost,
            ..built.losses
        };
        let record = BodyRecord {
            outlived: built.arms.outlived_binders(&locals.regions, &built.loans),
            loans: built.loans,
            regions: locals.regions,
            definitions: locals.definitions,
            ..BodyRecord::default()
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
