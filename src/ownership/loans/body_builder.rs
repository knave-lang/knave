use super::arm_exits::ArmExits;
use super::body_record::BodyRecord;
use super::body_records::BodyRecords;
use super::control_flow_graph::ControlFlowGraph;
use super::finished_body::FinishedBody;
use super::holdings::Holdings;
use super::lender::Lender;
use super::loan_table::LoanTable;
use super::loop_heads::LoopHeads;
use super::loop_scope::LoopScope;
use super::losses::Losses;
use super::point_id::PointId;
use super::receipts::Receipts;
use super::value_regions::ValueRegions;
use super::value_use::ValueUse;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::TypedBinder;

#[derive(Default)]
pub struct BodyBuilder<'w> {
    graph: ControlFlowGraph,
    loans: LoanTable,
    receipts: Receipts,
    regions: ValueRegions,
    loops: LoopHeads<'w>,
    losses: Losses<'w>,
    arms: ArmExits<'w>,
}

impl<'w> BodyBuilder<'w> {
    pub fn join(&mut self, before: &[PointId]) -> PointId {
        self.graph.join(before)
    }

    pub fn read(&mut self, at: PointId, binding: BindingId, span: Span) -> PointId {
        let point = self.graph.join(&[at]);
        self.graph.using(point, ValueUse::read(binding, span));
        point
    }

    pub fn define(&mut self, point: PointId, binder: &TypedBinder, held: &Holdings) {
        self.graph.define(point, binder.binding);
        self.regions.flow_into(binder.binding, held);
        let lost = held.lost();
        if !lost.is_empty() {
            (self.losses.defined.entry(binder.binding).or_default()).extend(lost);
        }
    }

    pub fn lender(&mut self, point: PointId) -> Lender<'_> {
        let records = BodyRecords {
            graph: &mut self.graph,
            loans: &mut self.loans,
            receipts: &mut self.receipts,
        };
        Lender::new(records, point)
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
        let regions = built.regions.resolved();
        let record = BodyRecord {
            outlived: built.arms.outlived_binders(&regions, &built.loans),
            loans: built.loans,
            receipts: built.receipts,
            regions,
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
