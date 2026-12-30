use super::need::Need;
use super::node_id::NodeId;
use super::slot::Slot;
use super::slot_owner::SlotOwner;
use super::source::Source;
use super::text_value::TextValue;
use super::walk_context::WalkContext;
use crate::types::TypedExpr;

pub struct PlaceWrites<'c, 'w, 'p> {
    context: &'c mut WalkContext<'w, 'p>,
    call: &'c TypedExpr,
}

impl<'c, 'w, 'p> PlaceWrites<'c, 'w, 'p> {
    pub fn new(context: &'c mut WalkContext<'w, 'p>, call: &'c TypedExpr) -> Self {
        Self { context, call }
    }

    pub fn through_variable(mut self, variable: Slot, place: &TextValue) {
        let written = self.written();
        let changed = self.context.nodes().node(variable.clone());
        self.context.nodes().unite(written, changed);
        self.unite_with_place(changed, place);
        for (path, nested) in place.nested() {
            let inner = self.context.nodes().node(variable.nested(path));
            self.context.nodes().unite(inner, *nested);
        }
    }

    pub fn in_place(mut self, place: &TextValue) {
        let changed = Slot::from(SlotOwner::Written(self.context.scope().site(self.call)));
        let node = self.context.nodes().node(changed);
        self.context.nodes().require(node, Need::Owned);
        let written = self.written();
        self.unite_with_place(written, place);
    }

    pub fn into_parameter(self, place: &TextValue) {
        for (path, nested) in place.nested() {
            let written = Slot::new(
                SlotOwner::Written(self.context.scope().site(self.call)),
                path.clone(),
            );
            let written = self.context.nodes().node(written);
            self.context.nodes().unite(written, *nested);
        }
    }

    fn written(&mut self) -> NodeId {
        let site = self.context.scope().site(self.call);
        let written = Slot::from(SlotOwner::Written(site));
        self.context.nodes().node(written)
    }

    fn unite_with_place(&mut self, node: NodeId, place: &TextValue) {
        for (source, _, _) in place.sources() {
            if let Source::Slot(slot) = source {
                self.context.nodes().unite(node, *slot);
            }
        }
    }
}
