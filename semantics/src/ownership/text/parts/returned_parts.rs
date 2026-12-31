use rustc_hash::{FxHashMap, FxHashSet};

use super::{PairPart, PartFlows};
use crate::ownership::text::flow_graph::FlowGraph;
use crate::ownership::text::node_id::NodeId;
use crate::ownership::text::slot_owner::SlotOwner;
use crate::ownership::text::source::Source;

pub struct ReturnedParts<'g, 'v> {
    graph: &'g FlowGraph,
    parts: &'v PartFlows,
}

impl<'v> ReturnedParts<'_, 'v> {
    pub fn pour(parts: &'v PartFlows, graph: &mut FlowGraph) {
        if parts.pairs().is_empty() {
            return;
        }
        for part in (ReturnedParts { graph, parts }).found() {
            graph.receive(&part.slot, &part.stored, part.origin);
        }
    }

    fn found(&self) -> Vec<&'v PairPart> {
        let returned = self.returned_classes();
        (self.parts.pairs().iter())
            .filter(|part| (self.classes_of(&part.read)).any(|class| returned.contains(&class)))
            .collect()
    }

    fn returned_classes(&self) -> FxHashSet<NodeId> {
        let givers = self.givers();
        let mut returned = FxHashSet::default();
        let mut waiting = self.result_classes();
        waiting.extend(self.classes_of(self.parts.lent_fields()));
        while let Some(class) = waiting.pop() {
            if returned.insert(class) {
                waiting.extend(givers.get(&class).into_iter().flatten());
            }
        }
        returned
    }

    fn result_classes(&self) -> Vec<NodeId> {
        (self.graph.partition().classes().iter())
            .filter(|(_, members)| (members.iter()).any(|member| self.is_a_result(*member)))
            .map(|(class, _)| *class)
            .collect()
    }

    fn is_a_result(&self, node: NodeId) -> bool {
        matches!(self.graph.slot(node).owner(), SlotOwner::Result(_))
    }

    fn givers(&self) -> FxHashMap<NodeId, Vec<NodeId>> {
        let mut givers: FxHashMap<NodeId, Vec<NodeId>> = FxHashMap::default();
        for flow in self.graph.flows() {
            if let Source::Slot(giver) = flow.source {
                (givers.entry(self.class(flow.target)).or_default()).push(self.class(giver));
            }
        }
        for holder in self.parts.holders() {
            for read in self.classes_of(&holder.read) {
                (givers.entry(read).or_default()).extend(self.classes_of(&holder.held));
            }
        }
        givers
    }

    fn classes_of(&self, nodes: &[NodeId]) -> impl Iterator<Item = NodeId> {
        nodes.iter().map(|node| self.class(*node))
    }

    fn class(&self, node: NodeId) -> NodeId {
        self.graph.partition().class(node)
    }
}

#[cfg(test)]
mod tests {
    use super::{PairPart, PartFlows, ReturnedParts, Source};
    use crate::core::BindingId;
    use crate::ownership::text::flow_graph::FlowGraph;
    use crate::ownership::text::flow_origin::FlowOrigin;
    use crate::ownership::text::node_id::NodeId;
    use crate::ownership::text::slot::Slot;
    use crate::ownership::text::slot_owner::SlotOwner;
    use crate::ownership::text::text_value::TextValue;
    use crate::ownership::text::type_path::TypePath;
    use crate::source::{SourceId, Span};

    #[derive(Default)]
    struct PartsFixture {
        graph: FlowGraph,
        parts: PartFlows,
    }

    impl PartsFixture {
        fn span(position: usize) -> Span {
            Span::new(SourceId::new(0), position..position + 1)
        }

        fn result() -> Slot {
            Slot::from(SlotOwner::Result(BindingId::from_index(0)))
        }

        fn local() -> Slot {
            Slot::from(SlotOwner::Local(BindingId::from_index(1)))
        }

        fn stored() -> Slot {
            Slot::from(SlotOwner::Parameter(BindingId::from_index(2)))
        }

        fn field() -> Slot {
            Slot::from(SlotOwner::Field(BindingId::from_index(3), "left".into()))
        }

        fn part(position: usize) -> Slot {
            Slot::from(SlotOwner::PairPart(Self::span(position)))
        }

        fn text_of(&mut self, slot: Slot) -> TextValue {
            let node = self.graph.node(slot);
            TextValue::from(Source::Slot(node), Self::span(0))
        }

        fn flow(mut self, from: Slot, into: &Slot) -> Self {
            let text = self.text_of(from);
            self.graph.receive(into, &text, FlowOrigin::Written);
            self
        }

        fn reading(mut self, slot: Slot, stored: Slot) -> Self {
            let read = self.text_of(slot.clone());
            let stored = self.text_of(stored);
            self.add(slot, (read, stored))
        }

        fn reading_inside(mut self, slot: Slot, stored: Slot) -> Self {
            let inner = TypePath::default().child(0);
            let read = self.graph.node(slot.nested(&inner));
            let stored = self.graph.node(stored);
            self.add(
                slot,
                (
                    TextValue::default().nesting(inner.clone(), read),
                    TextValue::default().nesting(inner, stored),
                ),
            )
        }

        fn reading_a_field(mut self, holder: Slot) -> Self {
            let read = vec![self.graph.node(Self::field())];
            let holder = self.text_of(holder);
            self.parts.add_held_text(read, &holder);
            self
        }

        fn lending_the_field(mut self) -> Self {
            let field = self.graph.node(Self::field());
            self.parts.add_a_lent_field(field);
            self
        }

        fn add(mut self, slot: Slot, (read, stored): (TextValue, TextValue)) -> Self {
            self.parts.add_a_pair(PairPart {
                slot,
                read: read.nodes().collect(),
                stored,
                origin: FlowOrigin::Written,
            });
            self
        }

        fn flows_into(mut self, slot: Slot) -> usize {
            ReturnedParts::pour(&self.parts, &mut self.graph);
            let target: NodeId = self.graph.node(slot);
            (self.graph.flows().iter())
                .filter(|flow| flow.target == target)
                .count()
        }

        fn shares_its_class(mut self, first: Slot, second: Slot) -> bool {
            ReturnedParts::pour(&self.parts, &mut self.graph);
            let (first, second) = (self.graph.node(first), self.graph.node(second));
            self.graph.partition().class(first) == self.graph.partition().class(second)
        }
    }

    #[test]
    fn a_part_that_the_result_reads_receives_the_text_that_the_pair_stores() {
        let part = PartsFixture::part(1);
        let parts = PartsFixture::default()
            .reading(part.clone(), PartsFixture::stored())
            .flow(part.clone(), &PartsFixture::local())
            .flow(PartsFixture::local(), &PartsFixture::result());
        assert_eq!(parts.flows_into(part), 1);
    }

    #[test]
    fn a_part_that_only_a_local_reads_receives_no_text() {
        let part = PartsFixture::part(1);
        let parts = PartsFixture::default()
            .reading(part.clone(), PartsFixture::stored())
            .flow(PartsFixture::stored(), &PartsFixture::result())
            .flow(part.clone(), &PartsFixture::local());
        assert_eq!(parts.flows_into(part), 0);
    }

    #[test]
    fn a_part_of_a_returned_part_receives_the_text_that_its_pair_stores() {
        let (outer, inner) = (PartsFixture::part(1), PartsFixture::part(2));
        let parts = PartsFixture::default()
            .reading(inner.clone(), PartsFixture::stored())
            .reading(outer.clone(), inner.clone())
            .flow(outer, &PartsFixture::result());
        assert_eq!(parts.flows_into(inner), 1);
    }

    #[test]
    fn a_part_behind_a_returned_field_receives_the_text_that_its_pair_stores() {
        let part = PartsFixture::part(1);
        let parts = PartsFixture::default()
            .reading(part.clone(), PartsFixture::stored())
            .flow(part.clone(), &PartsFixture::local())
            .reading_a_field(PartsFixture::local())
            .flow(PartsFixture::field(), &PartsFixture::result());
        assert_eq!(parts.flows_into(part), 1);
    }

    #[test]
    fn a_part_in_a_lent_field_receives_the_text_that_its_pair_stores() {
        let part = PartsFixture::part(1);
        let parts = PartsFixture::default()
            .reading(part.clone(), PartsFixture::stored())
            .flow(part.clone(), &PartsFixture::field())
            .lending_the_field();
        assert_eq!(parts.flows_into(part), 1);
    }

    #[test]
    fn a_returned_part_shares_the_text_inside_it_with_its_pair() {
        let part = PartsFixture::part(1);
        let inside = part.nested(&TypePath::default().child(0));
        let parts = PartsFixture::default()
            .reading_inside(part, PartsFixture::stored())
            .flow(inside.clone(), &PartsFixture::result());
        assert!(parts.shares_its_class(inside, PartsFixture::stored()));
    }
}
