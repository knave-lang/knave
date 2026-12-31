use super::defined_local::DefinedLocal;
use super::local_values::LocalValues;
use super::owned_locals::OwnedLocals;
use crate::core::BindingId;
use crate::ownership::loans::awaiting::AwaitedLoans;
use crate::ownership::loans::control_flow_graph::ControlFlowGraph;
use crate::ownership::loans::held_value::HeldValue;
use crate::ownership::loans::holdings::Holdings;
use crate::ownership::loans::pending::PendingOperands;
use crate::ownership::loans::point_id::PointId;
use crate::ownership::loans::value_use::ValueUse;
use crate::source::Span;
use crate::types::TypedBinder;

pub struct LocalPoints<'b, 'w> {
    graph: &'b mut ControlFlowGraph,
    values: &'b mut LocalValues<'w>,
    awaited: &'b mut AwaitedLoans,
}

impl<'b, 'w> LocalPoints<'b, 'w> {
    pub fn new(
        graph: &'b mut ControlFlowGraph,
        values: &'b mut LocalValues<'w>,
        awaited: &'b mut AwaitedLoans,
    ) -> Self {
        Self {
            graph,
            values,
            awaited,
        }
    }

    pub fn read(&mut self, point: PointId, local: BindingId, span: Span) {
        (self.graph).using(point, ValueUse::read(HeldValue::of(local), span));
    }

    pub fn define(&mut self, point: PointId, local: DefinedLocal<'w>, held: &Holdings) {
        self.values.define(point, local, held);
        self.awaited.bind(local.binding, held);
        self.graph.define(point, local.binding);
    }

    pub fn define_replaced(&mut self, parameters: &'w [TypedBinder]) {
        for parameter in parameters {
            if self.values.owned().is_replaced(parameter.binding) {
                self.define(PointId::ENTRY, parameter.into(), &Holdings::default());
            }
        }
    }

    pub fn capture(&mut self, captured: BindingId) {
        self.values.capture(captured);
    }

    pub fn owned(self) -> &'b mut OwnedLocals {
        self.values.owned()
    }

    pub fn pending(self) -> &'b mut PendingOperands {
        self.values.pending()
    }
}
