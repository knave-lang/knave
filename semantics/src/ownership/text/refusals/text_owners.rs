use crate::core::BindingId;
use crate::ownership::ownership_cause::OwnershipCause;
use crate::ownership::owning_parameter::OwningParameter;
use crate::ownership::text::flow_graph::FlowGraph;
use crate::ownership::text::node_id::NodeId;
use crate::ownership::text::parameters::written_parameter::WrittenParameter;
use crate::ownership::text::representation::Representation;
use crate::ownership::text::slot_classes::SlotClasses;
use crate::ownership::text::source::Source;
use crate::ownership::text::text_decision_table::TextDecisionTable;
use crate::ownership::text::text_names::TextNames;
use crate::ownership::text::transfer::Transfer;
use crate::source::Span;

pub struct TextOwners<'r, 'g> {
    graph: &'g FlowGraph,
    classes: &'r SlotClasses<'g>,
    table: &'r TextDecisionTable<'g>,
}

impl<'r, 'g> TextOwners<'r, 'g> {
    pub fn new(
        graph: &'g FlowGraph,
        classes: &'r SlotClasses<'g>,
        table: &'r TextDecisionTable<'g>,
    ) -> Self {
        Self {
            graph,
            classes,
            table,
        }
    }

    pub fn parameter<'p>(
        &self,
        class: NodeId,
        names: &TextNames<'p>,
    ) -> Option<OwningParameter<'p>> {
        (self.classes.members().nodes(class).iter())
            .filter_map(|member| self.graph.nodes().slot(*member).parameter())
            .find_map(|parameter| {
                let written = names.written_parameter(parameter)?;
                Some(OwningParameter {
                    function: written.function,
                    parameter: names.name(parameter),
                    cause: self.cause(parameter, &written)?,
                })
            })
    }

    fn cause(
        &self,
        parameter: BindingId,
        written: &WrittenParameter<'_>,
    ) -> Option<OwnershipCause> {
        if written.binder.annotated {
            return Some(OwnershipCause::Declaration(written.binder.span));
        }
        (self.owning_use(parameter).map(OwnershipCause::Use))
            .or_else(|| self.lent_use(parameter).map(OwnershipCause::LentUse))
            .or_else(|| {
                (self.new_value(parameter, written.written_in)).map(OwnershipCause::NewValue)
            })
    }

    fn owning_use(&self, parameter: BindingId) -> Option<Span> {
        (self.classes.graph().flows().iter())
            .filter(|flow| {
                flow.transfer == Transfer::Move
                    && self.reads(flow.source, parameter)
                    && self.graph.nodes().slot(flow.target).parameter() != Some(parameter)
            })
            .find(|flow| {
                self.table
                    .of_class(self.classes.class(flow.target))
                    .takes_ownership()
            })
            .map(|flow| flow.span)
    }

    fn lent_use(&self, parameter: BindingId) -> Option<Span> {
        (self.classes.graph().flows().iter())
            .filter(|flow| self.reads(flow.source, parameter))
            .find(|flow| {
                let target = self.classes.class(flow.target);
                self.graph.nodes().slot(flow.target).parameter() != Some(parameter)
                    && self.table.of_class(target) == Representation::Lent
            })
            .map(|flow| flow.span)
    }

    fn reads(&self, source: Source, parameter: BindingId) -> bool {
        matches!(source, Source::Slot(node) if self.graph.nodes().slot(node).parameter() == Some(parameter))
    }

    fn new_value(&self, parameter: BindingId, function: Span) -> Option<Span> {
        let node = (self.classes.graph().flows().iter()).find(|flow| {
            flow.transfer == Transfer::Move
                && function.contains(flow.span)
                && self.graph.nodes().slot(flow.target).parameter() == Some(parameter)
        });
        node.map(|flow| flow.span)
    }
}
